# ADR-0007 — Dioxus Version Strategy

- **Status:** **Approved — 2026-12-12** (explicit project-owner approval for latest stable)
- **Date:** 2026-12-08 (rev. 2; approval recorded 2026-12-12)
- **Selected version:** **0.7.10** (latest stable as of correction round)

## Context

The workspace originally pinned `dioxus = "0.7.1"` in `[workspace.dependencies]`; latest stable at the time of architecture review was **0.7.10** (crates.io, 2026-07-30; same 0.7 minor line, bug-fix releases). The owner has authorized upgrading to the latest stable release available during this correction round.

## Semantics (stated precisely)

- `"0.7.10"` in Cargo is a **caret requirement**: `>=0.7.10, <0.8.0`. It is a lower bound.
- **`Cargo.lock` is the pin**: it records the exact resolved version of every transitive dependency and makes builds reproducible. For applications/binaries the lockfile should be committed (this is an app workspace — all five packages produce binaries).
- Consistency across the workspace comes from `[workspace.dependencies]`: platform crates declare `dioxus = { workspace = true }`, so one manifest entry governs every crate. (Verified pattern: the template's platform crates already reference workspace deps.)

## Decision

**Use `dioxus = "0.7.10"` in `[workspace.dependencies]`**, with the first full workspace resolve producing `Cargo.lock` (committed).

1. `dioxus = "0.7.10"` in `[workspace.dependencies]` (manifest edit in P0 — the only dependency change P0 makes).
2. First full workspace resolve → commit `Cargo.lock`.
3. All Dioxus-family crates (dioxus, dioxus-fullstack, dioxus-router, …) resolve as one family through the `dioxus` crate's own versioned deps — we do **not** list them individually, avoiding family skew.
4. Future upgrades: deliberate, per-AGENTS.md, with the lock diff as the review artifact.

## Compatibility Verification

### Rust Toolchain Requirements
- Dioxus 0.7.10 requires Rust **1.83.0** or later (from `cargo info dioxus`).
- Current project toolchain: **1.100.1** (verified via `rustc --version`).
- ✅ Compatible.

### Dependency Compatibility
| Dependency | Version | Compatibility |
|------------|---------|---------------|
| axum | 0.8.9 (with `ws` feature) | ✅ Compatible with dioxus-server 0.7.10 (internal axum 0.8.4+) |
| tokio | 1.42 | ✅ Compatible |
| serde | 1.0 | ✅ Compatible |
| uuid | 1.17 | ✅ Compatible |
| futures | 0.3 | ✅ Compatible |
| tower | 0.5 | ✅ Compatible |

### Platform-Target Compilation Checks
- `wasm32-unknown-unknown`: ✅ PASS (`chess-core`, `api`, `web`)
- Native (Linux): ✅ PASS (all crates)

### Dioxus APIs Verified for Fullstack/Axum Integration
- `ServeConfig::context_provider` / `context_providers` — provides context to SSR root **and** server functions
- `FullstackState::new` — creates fullstack state from serve config and root component
- `DioxusRouterExt::register_server_functions` — registers server function endpoints on axum router
- `DioxusRouterExt::serve_static_assets` — serves static assets
- `FullstackState::render_handler` — renders SSR HTML
- `Extension` extractor — for custom axum routes to access shared `AppState`

## Changed Dependency Declarations

### Root `Cargo.toml` (workspace)
```toml
[workspace.dependencies]
dioxus = { version = "0.7.10" }
```

All platform crates use `dioxus = { workspace = true }` with appropriate features.

### `Cargo.lock` Changes
First full workspace resolution with 0.7.10 produces a new lockfile locking all transitive dependencies. The lockfile is committed for reproducible builds.

## Documentation Files Updated
- `AGENTS.md` — Dioxus dependency examples updated to 0.7.10
- `README.md` — Technology stack and guidelines updated to 0.7.10
- `docs/architecture/overview.md` — Status line and version reference updated
- `docs/architecture/decisions/0007-dioxus-version.md` — This ADR updated to Approved status
- `docs/architecture/platform-support.md` — Version references updated (see below)

## Validation Results
```bash
cargo check --workspace              # ✅ PASS
cargo test --workspace               # ✅ PASS (12 tests in chess-core)
cargo fmt --all --check              # ✅ PASS
cargo clippy --workspace --all-targets --all-features  # ✅ PASS (warnings only)
cargo check -p chess-core --target wasm32-unknown-unknown  # ✅ PASS
cargo check -p api --target wasm32-unknown-unknown  # ✅ PASS
cargo check -p web --target wasm32-unknown-unknown  # ✅ PASS
```

## Consequences
- Reproducible builds from P0 on; CI can cache on the lockfile.
- `dx` CLI version recorded in P0 notes (CLI and library versions are compatible within 0.7.x per Dioxus policy).
- Risk: 0.7.10 behavior deltas vs 0.7.1 docs — mitigated because the integration evidence (ADR-0001/0005) was gathered from 0.7.1 *source* and 0.7.10 docs; S-S1 spike in P0 re-validates on the resolved version.
- The `chess-core` facade and shared-state spike compile and pass all tests on 0.7.10.