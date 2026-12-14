---
name: meshforge-sfx-audio
description: >-
  [MESHFORGE · Procedural SFX & Audio QA] Complete playbook for MeshForge's zero-dep pure-Rust procedural SFX DSP engine:
  Layer-1 oscillators/modal/Karplus/noise/biquad/reverb Micro-DSL, Layer-2 thin presets, deterministic variations,
  numeric Audio QA (`sfx-audit --autofix --strict` + waveform/spectrogram PNG), and frame-exact scene timeline sync (`sfx-sync`).
---

# MeshForge Procedural SFX & Audio QA Playbook

## Core Architecture (0 External Deps, Pure Rust DSP)
MeshForge synthesizes game-ready sound effects (`.wav` 16/24-bit mono/stereo) natively in pure Rust with **zero external runtime dependencies** (no ffmpeg, Python, SoX, or external DAW required), following the **2-Layer Composable Rule**:
- **Layer 1 — Universal Parametric DSP Primitives (`src/sfx/dsp.rs`)**:
  - **Oscillators & Physical Synthesis**: PolyBLEP anti-aliased `saw`, `sq`, `pulse` (`pw=`), plus `sine`, `tri`, `fm` (`fm=ratio,index,decay`), `ring`, true-stereo uncorrelated noise (`noise:white|pink|brown|crackle`), stereo `karplus` (`damp=`), stereo micro-detuned `modal` resonator bank (`freqs=`, `decay=`), and stereo Hann-windowed granular synthesis (`grain`, `density=`, `detune=`, `width=`) for organic fire/magic/shimmer/wind clouds.
  - **Stereo Unison, Curves, Sidechain & Modulation**: `unison=1..7` + `detune=cents` + `width=0..1` true stereo spread, `rev=1` reverse buffer (suction whooshes/risers), `env=a,d,s,r`, 2-point or multi-point pitch contours (`f=440->55` or `f=80->620@0.6->45`), per-layer sidechain envelope ducking (`duck=triggerIdx[,depth,rel_ms]`), per-sample Cytomic ZDF SVF filter sweeps (zero zipper noise), LFOs (`lfo=hz,depth,amp|pitch|filter`).
  - **Per-Layer & Master FX**: ZDF SVF (`lp|hp|bp|notch|peak`), 4x-oversampled warm saturation (`dist`, `fold`), `crush`, tape-damped `delay`, quadrature stereo `chorus` (`rate_hz,depth_ms,mix`), 8-channel Modulated Hadamard FDN stereo `reverb` (zero metallic ringing), `comp`, smooth envelope `limiter`, `norm`, `dc`, `trim`, `fade`.
  - **Sound Design Rule (Avoid Robotic Beeps)**: Prefer sculpted stereo noise, reversed suction (`rev=1`), brief 40–80ms anticipation silence pockets, detuned `unison=5..7` low-passed chords, and gentle saturation (`dist=0.5..1.5`) over raw high-drive FM sirens or fast tremolo LFOs.
- **Layer 2 — Thin Editable Presets (`src/sfx/presets.rs`)**:
  - 36 compact editable DSL recipes built strictly on Layer 1:
    - **Combat**: `whoosh`, `sword_whoosh`, `slash`, `impact`, `hit_thud`, `explosion`, `heavy_slam`, `body_fall`, `parry_clang`, `laser`, `plasma_shot`, `mag_click`, `pickaxe_hit`, `axe_chop`, `jump_launch`, `land_impact`, `wing_beat`.
    - **Magic / Anime VFX**: `magic_charge`, `lightning`, `fireball_cast`, `ice_shatter`, `portal_hum`, `black_flash`, `powerup`, `heal_chime`.
    - **UI / Foley / Retro**: `ui_click`, `ui_hover`, `ui_confirm`, `ui_error`, `coin`, `loot_drop`, `footstep`, `espresso_steam`, `sip_bite`, `retro_jump`, `retro_hit`.

## Mandatory AI Workflow (Numeric Audio QA Before Listening)
1. **Discover Syntax On-Demand**: Run `meshforge spec sfx` (or `meshforge sfx-spec` / MCP `sfx_spec`). List presets via `meshforge sfx --presets`.
2. **Author Modularly & Parametrically**:
   - Compose custom sounds in 1 line (`|`) or multi-line `.sfx` files with `include "shared.sfx"`, `param key = val` / `let?`, and CLI `--var key=val`.
   - Always generate `--variations 3..5` for gameplay actions (slashes, impacts, footsteps, UI clicks) so in-game playback never sounds robotic.
3. **Verify Numerically First (`<5 ms`)**:
   - Run `--audit --strict` (or `meshforge sfx-audit file.wav` / MCP `sfx_audit`) to verify:
     - `clipping_samples == 0`
     - `peak_dbfs` in healthy range (`-18 .. -0.5 dBFS`)
     - `dc_offset` near `0`
     - `lead_silence_ms < 80 ms` (zero gameplay trigger lag)
     - `spectral_centroid_hz` and `band_energy` (`sub_pct`, `low_pct`, `mid_pct`, `high_pct`) match the intended sound character (e.g., explosions heavy in `sub`/`low`, glass/metal bright in `mid`/`high`).
   - Add `--autofix` to automatically remove DC offset, trim excess silence with click-free fades, and apply soft-knee limiting + `-1 dBFS` peak normalization.
   - Optionally export `--spectrogram spec.png` (dual Waveform + Log-Frequency STFT Spectrogram PNG) for visual QA.
4. **Sync Directly With 3D Animation & VFX Timelines**:
   - Declare custom procedural recipes inside `.mforge` scenes via `sfx_def <name> "<sfx micro-dsl>"` and trigger them via `sfx <t> <name> [vol=1 pan=0 pitch=1]` or `event <clip> <t> play_sfx <name>`.
   - Run `meshforge sfx-sync -i scene.mforge -o out/audio --spectrogram out/audio/mix.png` (or MCP `sfx_sync`) to render every unique `.wav`, a frame-exact hitstop-aware stereo `timeline_mix.wav`, and `sfx_manifest.json`!

## CLI & MCP Quick Reference
```powershell
# 1. Synthesize custom layered slash + 4 variations + audit + spectrogram
.\target\release\meshforge.exe sfx "sfx cyber_slash dur=0.45 | layer noise:pink hp=400 lp=5600->850 env=0.01,0.12,0,0.20 | layer fm f=360->65 fm=2.4,5.5,0.12 dist=2.2 | layer modal t0=0.015 freqs=1480,2420,3910 decay=0.18 | fx reverb 0.35,0.45,0.16 | dc | limiter -0.5 | norm -1" -o out/cyber_slash.wav --variations 4 --audit --strict --spectrogram out/cyber_slash.png

# 2. Override a Layer-2 preset with --var or header overrides
.\target\release\meshforge.exe sfx "explosion dur=1.6 pitch=0.82" -o out/boss_boom.wav --autofix --audit --strict

# 3. Audit & autofix any external .wav file
.\target\release\meshforge.exe sfx-audit raw_hit.wav --autofix -o fixed_hit.wav --spectrogram fixed_hit.png --strict

# 4. Sync all animation/VFX clip SFX events from a .mforge scene
.\target\release\meshforge.exe sfx-sync -i scene.mforge -o out/audio --spectrogram out/audio/timeline.png
```
- **MCP Tools (`--profile sfx` or `core` or `all`)**: `sfx_spec`, `sfx_exec`, `sfx_audit`, `sfx_sync`.
- **Batch Jobs (`meshforge batch jobs.json`)**: `{ "name": "slash", "sfx": "slash.sfx", "vars": {"pitch": "0.9"}, "variations": 3, "autofix": true, "out": "audio/slash.wav" }`.
- **Engine Export Note**: `.wav` (16/24-bit) imports directly into Godot 4, Unity, Unreal Engine 5, Web Audio, AND Roblox Open Cloud (`meshforge roblox-push out/slash.wav` uploads `.wav`, `.ogg`, and `.mp3` as `Audio` assets directly!).
