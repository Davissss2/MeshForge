---
name: meshforge-rendering-qa
description: >-
  [MESHFORGE · CPU GGX & BVH Path Tracer QA] Guide to MeshForge's dual CPU PBR renderers (fast GGX rasterizer and BVH Monte Carlo Path Tracer),
  diagnostic AOVs, `qa-diff`, and the mandatory visual QA workflow for verifying MeshForge renders.
  Use when tuning lighting, shading, denoising, bloom, shadows, or validating MeshForge renders.
---

# MeshForge Rendering Engines & Visual QA Playbook

## Dual Pure-Rust CPU Renderers (0 GPU)

### 1. Fast Studio GGX Rasterizer & Alpha Icon Renderer (`src/render/`)
- **Best for**: Rapid iteration (~200 ms per 720p 2x-SSAA frame), 4-view contact sheets (`--sheet`, ~200 ms with shared `PreparedRenderScene` & shadow map), and transparent UI icons (`render_icon_rgba_alpha`).
- **Pipeline**:
  1. Parallel culled directional shadow map (`src/render/shadow.rs`) with slope-scaled bias + 5x5 PCF.
  2. 16-row strip-binned dynamic work queue (`src/render/raster.rs`, `src/render/shade.rs`): per-strip L2-hot Z+TriID visibility prepass with incremental barycentrics (1x shading/pixel; backdrop & reflective shadow-catcher floor evaluated ONLY on uncovered pixels).
  3. Dedicated `em_buf` (`mat.em_int > 0.01` only -> zero specular fireflies), parallel SSAO, emissive bloom, Blender-grade HDR compositor post-FX (`src/render/post_cinematic.rs`: anamorphic streaks, 4-point star glare, radial impact zoom-blur, chromatic aberration, vignette/sat/contrast), and 2x2 SSAA + ACES/AgX + sRGB LUT resolve (`src/render/post.rs`).
  4. **Transparent Alpha Icons (`render_icon_rgba_alpha`)**: 2x SSAA averaging ONLY covered geometry/outline samples (`(flags & 2) != 0`) -> crisp anti-aliased alpha edges with zero white background halo on cel outlines.
  5. **Low-Priority Worker Pool & Lean RAM (`src/pool.rs`)**: Leaves OS CPU headroom by default (`--threads N` overrides), cutting peak render/filmstrip/GIF RAM 2–5x.

### 2. Mini-Cycles BVH Path Tracer (`src/pathtrace/`)
- **Best for**: Hero renders (`--pathtrace --samples 32..48`), refractive glass, clearcoat lacquer, organic SDF trees with `sss`, real GI, and cinematic VFX 3.0 renders.
- **Pipeline**:
  1. Cache-hot `TriGeom` (36B) + cold `BlasTriShade` (with welded per-vertex `curv`) + 32B `BvhNode` with 8-bin centroid SAH splits (`src/pathtrace/bvh.rs`).
  2. Multithreaded Monte Carlo tracing (`src/pathtrace/trace.rs`) with NEE, GGX VNDF, clearcoat, dielectric refraction, procedural refractive `water`, curvature `edge`/`cavity` shading, geometry-driven `tex=graph:` masks, full sakuga VFX shader parity (`erode`, `alpha_cut`, `ramp`, `streaks`, `fade_u/v/r`), 3D burning `dissolve`, wrapped backlit `vol` smoke, and skipped bloom when scene has zero emissives.
  3. Variance-aware 3x3 edge-preserving firefly outlier clamp + 4-pass SVGF variance-guided albedo-demodulated Joint-Bilateral À-Trous denoiser (`src/pathtrace/denoise.rs`) + full HDR `post_cinematic` compositor pass (`streaks`, `star`, `chroma`, `radial_blur`, `vignette`, `sat`, `contrast`) before tonemapping.

### 3. Optional Human-Only WebGL2 Viewport (`--features web-ui`)
- Compiled ONLY when `--features web-ui` is enabled; **NEVER** launch or use it in headless AI workflows.

## Mandatory Visual QA & 1:1 Reference Image Recreation Loop
**STRICT HEADLESS-ONLY**: NEVER launch `meshforge ui`, NEVER bind any HTTP port, and NEVER preview in a web browser. Render all QA PNGs and filmstrips exclusively via headless CLI (`meshforge exec`, `meshforge render`, `meshforge filmstrip --dsl "..."`).

Never trust headless stdout alone when changing shaders, presets, VFX, or CSG — and run numeric spatial checks (`meshforge query contacts|clearance|bones`) FIRST before burning vision tokens. Available diagnostic AOVs include `--aov wire|normal|depth|uv|albedo|rough|clay|winding|overdraw|id|skeleton` (`id` = Cryptomatte per-object segmentation mask; `skeleton` = X-ray bones + IK targets + COM plumb-line over clay). Whenever the user gives a **reference image** to recreate:
1. **Audit Bottlenecks First (Generality Test)**: Identify every visual element in the reference that MeshForge cannot yet achieve cleanly in few tokens. Separate **universal primitives** (physical optics, parametric sky channels, composable texture graph nodes, unified scatter/groom) from **scene-specific styling** (colors, proportions, composition).
2. **Build Universal Parametric Tools in Rust (Layer 1) + Optional Presets (Layer 2)**: Never hardcode single-theme skies, textures, or modifiers in Rust. Implement compact parametric Layer-1 capabilities so the AI can compose this reference *and* any new variation directly from DSL (`env ... zenith= horizon= stars= nebula= clouds= moon=`, `tex=graph:...`, `mod ... coat:...`).
3. **Render Headless Matching Aspect Ratio**: Render high-res PNG (`--res 720` or `768`) or temporal `--filmstrip` via headless `meshforge.exe`.
4. **Side-by-Side Visual QA vs Reference**: Delegate visual comparison of BOTH the reference image and rendered PNG to a read-only `research` subagent (preserving prompt cache in heavy sessions) returning terse factual diffs.
5. **Iterate Until 1:1 AAA Match (DO NOT STOP EARLY)**: Fix every silhouette, pose, proportion, hair/prop, VFX density, rim light, bloom saturation, and camera angle discrepancy. Repeat build -> render -> side-by-side QA until the render achieves professional AAA parity with the original photo.
6. Check this 8-point visual checklist:
   - **Reference Fidelity**: Exact camera angle (low-angle/3Q), pose, silhouette, palette, lighting contrast, and VFX composition match the reference image.
   - **Framing**: Full subject + key VFX/pedestal fits cleanly without awkward unintended clipping.
   - **Bloom & Saturation**: Only true emissives glow; chroma-preserving HDR bloom keeps tight white cores + deep saturated colored halos (zero whiteout soup or specular fireflies).
   - **Roughness / Specular**: Foliage, bark, dirt, fabric, and stone look matte/velvety; metals/clearcoat show crisp highlights.
   - **Backdrop / Void**: Seamless studio cyclorama OR pure pitch-dark `env void` / `env void_purple` with zero unwanted studio floor.
   - **CSG / Caps / Voxels**: Zero stray floating shards, blocked bores, internal Z-fighting, or hard polygon VFX cutoffs.
   - **Attachments**: Limbs, hands, fingers, hair tufts, weapons, and VFX origins visibly connect cleanly.
   - **Token Ratio**: Confirm `dsl~Ntok` stays 95-99.9% below raw `.obj` thanks to reusable 1-line Rust tools.
