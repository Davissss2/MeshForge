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
- **Best for**: Final hero renders (`--pathtrace --samples 32..48`), refractive glass, clearcoat lacquer, organic SDF trees with `sss`, real GI, and cinematic VFX 3.0 renders (use fast GGX rasterizer `--res 512..640` during blockout/iteration passes before spending path-tracer samples).
- **Pipeline**:
  1. Cache-hot `TriGeom` (36B) + cold `BlasTriShade` (with welded per-vertex `curv`) + 32B `BvhNode` with 8-bin centroid SAH splits (`src/pathtrace/bvh.rs`).
  2. Multithreaded Monte Carlo tracing (`src/pathtrace/trace.rs`) with NEE, GGX VNDF, clearcoat, dielectric refraction, procedural refractive `water`, curvature `edge`/`cavity` shading, geometry-driven `tex=graph:` masks, full sakuga VFX shader parity (`erode`, `alpha_cut`, `ramp`, `streaks`, `fade_u/v/r`), 3D burning `dissolve`, wrapped backlit `vol` smoke, and skipped bloom when scene has zero emissives.
  3. Variance-aware 3x3 edge-preserving firefly outlier clamp + 4-pass SVGF variance-guided albedo-demodulated Joint-Bilateral À-Trous denoiser (`src/pathtrace/denoise.rs`) + full HDR `post_cinematic` compositor pass (`streaks`, `star`, `chroma`, `radial_blur`, `vignette`, `sat`, `contrast`) before tonemapping.

### 3. Optional Human-Only WebGL2 Viewport (`--features web-ui`)
- Compiled ONLY when `--features web-ui` is enabled; **NEVER** launch or use it in headless AI workflows.

## Mandatory Visual QA & AAA Perfection Gate (`>= 9/10`)
> Global Headless-Only & Zero-Laziness policies live in `.agents/rules/meshforge-core.md`. Always run `meshforge check -i scene.mforge` (`<5 ms` numeric preflight) or `meshforge qa-pack -i scene.mforge -o qa/ --sheet` (fused 1-turn numeric + render framing QA JSON + diagnostic PNGs) BEFORE burning vision tokens. `--qa-json` reports `fill_pct`, `border_clip_sides`, `center_offset`, `whiteout_pct`, `dark_clip_pct`, `mean_luma`, `luma_std`, and `sat_mean`. Available diagnostic AOVs: `--aov wire|normal|depth|uv|albedo|rough|clay|winding|overdraw|id|skeleton|weights[:bone]`.

### Fast Multi-Pass Refinement Loop (1 Build, Minimal Vision Tokens)
1. **Audit Bottlenecks First**: Run `meshforge check -i scene.mforge --strict` to catch syntax, framing clipping, floating parts, and rig/VFX issues numerically before rendering.
2. **Domain-Required Diagnostic Renders (Genuine Multi-Angle Proof)**:
   - **3D Models / Props / Characters (Reference Recreation Standard)**: Always parameterize `param shot = hero` + `cam_def hero|three_quarter|side|back` + `cam use $shot` and render ALL 4 genuine angles via `--var shot=hero` (at exact reference aspect/resolution) + `--var shot=three_quarter`, `--var shot=side` (90°), `--var shot=back` (180°), plus `meshforge qa-diff hero.png ref.png` (`border_clip_sides: []`, `size_ratio`, `silhouette_iou`, `palette_delta_e`, `fg_ciede2000`). Note: `--sheet` is a boolean 4-view flag (`front/3-4/side/top`) that omits `back`, so use `--var shot=...` or `--qa-sheet` whenever verifying 360° back geometry!
   - **Environments / Worlds**: Define `cam_def` landmarks (`establishing`, `top`, `landmark_*`) and render in 1 pass via `--shots all --contact qa.png` or `-o renders/`.
   - **Rigs & Animations**: `--shots hero,skeleton --contact rig_qa.png` + 6–8 frame `--filmstrip` covering anticipation, peak action, impact/hitstop, and follow-through.
   - **Sakuga / Game VFX**: `meshforge check` + multi-frame `--filmstrip` showing buildup, animated `post`/emitter climax + `impact_frame bw|invert`, and clean dissipation.
3. **Persistent Adversarial Visual Critic Subagent (Reject Mediocrity)**: Spawn ONE read-only `research` critic subagent and **reuse it across V1..Vn via `send_message`** (preserves defect history & avoids loading bulk PNGs into the main session). Feed Reference + ALL 4 genuine angles (`hero`, `3/4`, `side`, `back`); instruct it to score subscores (`Backdrop`, `Proportions/Silhouette`, `Face/Paint/Detail`, `Hero Feature`, `Limbs/Secondary Craft`, `Lighting/Palette`, `360-Back/Side`) and **REJECT anything `< 9.0/10` or with ANY clipping, seam gap, floating part, UV glitch, flat plastic shading, stiff pose, or cropped framing**.
4. **Iterate Relentlessly & Upgrade Engine on Bottlenecks Until `PASS >= 9.0/10 — ZERO DEFECTS`**: Fix EVERY reported issue (both major and minor — never dismiss defects as "acceptable" or "optional polish"). If a defect stems from a missing universal capability or engine bug (e.g., UV flip, missing 3D paint op, normals, framing), fix/upgrade the universal Layer-1 Rust tool first (zero-warning release build + regression test), then re-render ALL 4 angles and re-critique until explicit sign-off! Finish by exporting raw `.glb` and presenting a `<name>_qa.md` comparison carousel artifact (Final Hero vs Reference + 360° turnaround).
5. **10-Point AAA Perfection Checklist**:
   - **Silhouette & Proportion**: Unmistakable iconic read at thumbnail AND close-up; layered primary/secondary/tertiary craft (zero bare primitive soup).
   - **Reference / Lore Fidelity**: Exact camera angle, pose, architectural landmarks, palette, and lighting mood.
   - **Framing & Composition**: Clean sky/ground headroom; zero accidental clipping of crests, weapons, spires, or VFX trails.
   - **Bloom & VFX Readability**: Only true emissives glow; crisp hot cores + deep saturated colored rims/ink outlines + layered arcs/sparks/cracks (zero milky haze or specular fireflies).
   - **PBR Material Contrast**: Matte organic stone/wood/foliage/fabric (`r >= 0.82`) contrasting crisp metals/clearcoat/glass/water; subtle `edge`/`cavity` wear.
   - **Rig & Animation Craft (When Animated)**: Clear anticipation, strong line-of-action, curved arcs, weight shift/COM balance, secondary cape/hair overlap (`spring_bone`/`sim_cloth`), impact hitstop, zero foot-skate or double-offset attachments.
   - **Lighting, Shadows & Atmosphere**: Crisp directional key shadows + cool/warm rim separation + properly scaled `fog` (zero foreground washout).
   - **Watertightness & Clean Contacts**: Zero stray floating shards, clipped walls/roofs, blocked bores, Z-fighting, or disconnected stairs/bridges.
   - **Botanical & Environmental Depth**: Grounded wide-base terrain/mountains, visible water tint/reflections, rich blossom/pine foliage cards (no flat sticker quads).
   - **Token Ratio & Reuse**: Clean modular `.mforge` (`include` + `param` + `--var`), zero monoliths.
