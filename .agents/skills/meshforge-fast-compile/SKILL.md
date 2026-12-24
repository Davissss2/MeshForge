---
name: meshforge-fast-compile
description: >-
  [MESHFORGE · Fast Rust Compile Engineering] Workspace crate boundaries, aligned dev/test Cargo profiles,
  RUSTFLAGS cache hygiene, crate-scoped iteration commands, and anti-bloat rules to keep MeshForge builds sub-second
  to few seconds. Load whenever editing Cargo.toml, refactoring Rust modules, adding new crates/deps, or diagnosing slow builds.
---

# MeshForge Fast-Compile Engineering Playbook

## 1. Workspace Crate DAG (NEVER Break Acyclicity!)
MeshForge splits ~167k lines across 5 workspace crates so Cargo compiles independent subsystems in parallel and incremental edits only touch the edited leaf crate:

```
crates/meshforge-presets       (~2.5k L, 0 deps)           <- cached forever
          ▲
crates/meshforge-engine        (~92k L, 3D/render/SDF/SFX) <- core engine + image decoders + roblox_assets
     ▲          ▲
crates/meshforge-game-export   (~9.1k L, Roblox/Godot/UE/Unity exporters)
          ▲     ▲
crates/meshforge-ui            (~25k L, Game UI Maker + WCAG + Roblox UI compiler)
          ▲     ▲
. (root `meshforge` bin/facade: main.rs, mcp/, cli_*, tests*.rs)
```

### Hard Boundary Rules
1. **NEVER add reverse dependencies into `meshforge-engine`**:
   - Core 3D engine (`crates/meshforge-engine`) MUST NEVER depend on `meshforge-ui` or `meshforge-game-export`.
   - Shared low-level utilities (e.g. `img_decode`, `roblox_assets`, `UI_COMPACT_SPEC`) live in `meshforge-engine` and are re-exported by downstream crates.
2. **NEVER duplicate `mod ...;` in `src/main.rs`**:
   - `src/main.rs` MUST re-export from `meshforge::*` / workspace crates — duplicating `mod` declarations compiles the entire codebase twice.
3. **When to extract a new workspace crate**:
   - Extract a subsystem into `crates/meshforge-<name>` whenever it exceeds ~4,000 lines AND has one-way dependencies (no cycles back into `meshforge-engine`).

## 2. Cargo Profile Alignment & Linker Hygiene (`Cargo.toml` + `.cargo/config.toml`)
- **Zero-duplication `dev` / `test` alignment**:
  - `[profile.dev]` and `[profile.test]` MUST keep identical `opt-level`, `debug = 0`, `codegen-units = 256`, and `[profile.*.package.*]` overrides so `cargo check`, `cargo build`, and `cargo test` share 100% of `.rlib` caches in `target/debug`.
  - Keep `opt-level = 0` on root binary + game-export + presets + test harness (instant LLVM codegen on 11k lines of tests!), `opt-level = 1` on `meshforge-engine` and `meshforge-ui` (keeps CPU rasterizer/pathtrace & UI pixel-loop tests 5–8× faster!), and `opt-level = 2` on external deps (`serde`, `serde_json`, `flate2` — compiled once and cached).
  - Keep `test = false` + `doctest = false` on 0-test library crates (`src/lib.rs`, `meshforge-presets`, `meshforge-game-export`, `meshforge-ui`) and `doctest = false` on `meshforge-engine` so `cargo test` skips 4 empty test binaries and 5 `rustdoc` invocations.
  - Fast Cargo aliases in `.cargo/config.toml`: `cargo tf` (root bin tests) and `cargo tw` (full workspace tests, default parallelism — `pool.rs` uses non-blocking `try_lock()` so `--test-threads=2` is no longer needed).
- **Fast Linker**:
  - `.cargo/config.toml` enables `incremental = true`, `pipelining = true`, and `linker = "rust-lld.exe"` on `x86_64-pc-windows-msvc`.
- **Release vs Dist**:
  - Use `cargo build --release` (`opt-level = 2`, `lto = false`, `codegen-units = 256`, `incremental = true`) for fast local releases.
  - Reserve `cargo build --profile dist` (`opt-level = 3`, `lto = true`, `codegen-units = 1`, `strip = true`) strictly for GitHub Releases.

## 3. `RUSTFLAGS` Cache Hygiene (Biggest Hidden Trap!)
- Changing `RUSTFLAGS` (e.g. running `cargo check` with empty `RUSTFLAGS` and then `$env:RUSTFLAGS="-D warnings"; cargo test`) **invalidates 100% of Cargo's fingerprint cache across every crate** and triggers a full ~60–120s rebuild!
- **Mandatory rule**: Keep `RUSTFLAGS` consistent across the entire session:
  - Always set `$env:RUSTFLAGS="-D warnings"` once before your checks/tests/builds (or keep it unset during rapid `cargo check -p <crate>` loops and run a single final `$env:RUSTFLAGS="-D warnings"` release + test gate at phase end).

## 4. Crate-Scoped Fast Iteration Commands
Never rebuild the entire workspace when editing a single crate:

| Edited Area | Fastest Check (`~0.5–2s`) | Fastest Targeted Test |
| :--- | :--- | :--- |
| `crates/meshforge-ui/` | `cargo check -p meshforge-ui` | `cargo test -p meshforge-ui --quiet` |
| `crates/meshforge-game-export/` | `cargo check -p meshforge-game-export` | `cargo test -p meshforge-game-export --quiet` |
| `crates/meshforge-presets/` | `cargo check -p meshforge-presets` | `cargo test -p meshforge-presets --quiet` |
| `crates/meshforge-engine/` | `cargo check -p meshforge-engine` | `cargo test -p meshforge-engine <filter> --quiet` |
| `src/mcp/`, `src/cli_*.rs`, `src/main.rs` | `cargo check --bin meshforge` | `cargo test --bin meshforge <filter> -- --test-threads=2 --quiet` |
| Full workspace verification (phase end) | `cargo check --workspace --tests` | `cargo test --workspace -- --test-threads=2 --quiet` |

## 5. Code-Level Compile-Speed Discipline
- **File modularity (`<= ~500` lines)**: Smaller modules parallelize better across `codegen-units = 256` and minimize incremental invalidation radius.
- **Zero dependency bloat**: Keep external crates minimal (`serde`, `serde_json`, `flate2`). Never add heavy proc-macro or async stacks (`tokio`, `reqwest`, `wgpu`, `syn`/`quote` trees).
- **Avoid unnecessary generic monomorphization**: On cold paths (CLI, export, DSL, UI serialization), prefer concrete slices (`&[T]`, `&str`) or `&dyn Trait` over deeply nested generic functions/closures that force LLVM to duplicate IR across dozens of call sites.
- **Profile slowdowns empirically**: Run `cargo build --timings` (inspect `target/cargo-timings/cargo-timing.html`) before refactoring to verify where rustc/LLVM actually spends time.
