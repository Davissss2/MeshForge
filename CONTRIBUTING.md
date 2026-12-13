# Contributing to MeshForge

Thank you for helping make **MeshForge** an open, universal, AI-native 3D, VFX, Rigging & Game UI engine that anyone can use comfortably out of the box.

## Core Design Principles

1. **2-Layer Composable Architecture ("Generality Rule")**
   - **Layer 1 (Rust = Universal Primitives):** Never hardcode single-theme looks, personal asset IDs, or local paths in Rust. Every Rust feature should be a reusable mathematical, geometric, optical, or procedural primitive controlled via DSL parameters.
   - **Layer 2 (DSL / Examples / Thin Presets):** Specific looks, scenes, and HUDs belong in composable `.mforge` / `.uidsl` files (using `include`, `param`/`let?`, `token?`, and `--var` overrides) or thin parameterized shortcuts built strictly on top of Layer 1.
   - Before adding Rust code, ask: *"What universal primitive is missing so users and AI agents can compose this AND 50 other styles without recompiling?"*

2. **Zero External Runtime Dependencies & Clean-Room MIT**
   - Keep `Cargo.toml` dependencies minimal (`serde`, `serde_json`, `flate2`).
   - All graphics, CSG, SDF, rendering, path tracing, audio/lip-sync, and export code must be clean-room MIT implementations (never copy GPL code).

3. **Modularity & Zero Warnings**
   - Keep new modules focused and concise (`<= ~500` lines where practical).
   - Every PR must pass `RUSTFLAGS="-D warnings" cargo build --release` and `cargo test`.

4. **Privacy & Security**
   - Never commit personal data, local user paths (`C:\Users\...`, `/Users/...`), `.env` files, API keys, or `.meshforge_roblox_cache.json`.
   - Enforced automatically by the `privacy-guard` job in CI.

## Local Development Workflow

```bash
# 1. Build & verify with zero warnings
cargo test
cargo build --release

# 2. Check environment & capabilities
./target/release/meshforge doctor
./target/release/meshforge --version

# 3. Scaffold a scratch project and test the full loop
./target/release/meshforge init /tmp/mf_demo
./target/release/meshforge batch /tmp/mf_demo/meshforge.json
```

## Submitting a Pull Request

1. Fork the repository and create a topic branch (`feat/...`, `fix/...`, `docs/...`).
2. Add unit or integration tests in `src/tests.rs` (or module tests) covering your change.
3. Run `cargo test` and verify `cargo build --release` compiles with 0 warnings.
4. Keep PR descriptions concise: explain *what universal capability* was added or fixed and include a minimal reproducible `.mforge` / `.uidsl` snippet or CLI command.
