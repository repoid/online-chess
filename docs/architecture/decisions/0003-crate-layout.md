# ADR-0003 — Crate Layout: `chess-core`, `chess-models`, `game-server`

- **Status:** Proposed
- **Date:** 2026-12-08

## Context

The workspace has `packages/{web,desktop,mobile,ui,api}` and a
guidelines-only `crates/chess-core/`. The root AGENTS.md prescribes logical
separation (chess core, shared models, UI, frontend, backend, infrastructure)
and says: *"Adapt these responsibilities to the actual generated workspace.
Do not create unnecessary crates."*

## Decision

Add exactly three crates to the existing workspace. Membership is an
**explicit list, not globs**:

```toml
[workspace]
# P0: the five existing packages. Each new crate is appended as a single
# explicit entry together with its manifest (no crates/* glob — see below).
members = [
  "packages/api", "packages/desktop", "packages/mobile",
  "packages/ui", "packages/web",
]
```

| Crate | Depends on | Depends on (server only) | Contents |
|---|---|---|---|
| `crates/chess-core` | approved rules library (ADR-0002; proposed: cozy-chess), (serde opt) | — | `Position`, `Move`, `San`/`Uci`, FEN, PGN, `GameHistory`, game-result evaluation, perft/tests |
| `crates/chess-models` | chess-core, serde | — | DTOs & protocol types: envelopes, `GameEvent`, snapshots, profiles, time controls, results |
| `crates/game-server` | chess-core, chess-models, axum, tokio, sqlx (feat) | — | `GameRegistry`, `GameSession`, command pipeline, clocks, matchmaker, repository traits + file/PG adapters, WS handler |

Wiring changes (minimal):

- `packages/api`: `chess-core`, `chess-models` as normal deps;
  `game-server` under its existing `server` feature.
- `packages/ui`: `chess-core`, `chess-models` (normal), no `game-server`.
- Platform crates: unchanged dependency shape (`ui`, `api`); `packages/web`
  gains `game-server` + axum under its `server` feature (ADR-0001).

## Why not other layouts

- **No `chess-models` (types in `chess-core`)**: pollutes the rules crate
  with wire concerns and forces `serde` everywhere; violates
  `crates/chess-core/AGENTS.md` scope rules.
- **No `chess-models` (types in `api`)**: `game-server` would need to depend
  on `api` (Dioxus fullstack crate) to share protocol types — wrong
  direction, drags Dioxus into server session logic, and `api`'s server
  functions already depend on `game-server` ⇒ cycle.
- **No separate `game-server` crate (modules inside `api`)**: `api` is
  compiled for clients too; feature-gating an entire session runtime inside
  a Dioxus crate is fragile and hurts testability (session tests would need
  the full Dioxus feature graph).
- **`crates/` vs `packages/`**: `crates/` already exists for chess-core and
  signals "not a dioxus package"; new pure-Rust crates join it. Template
  structure otherwise preserved.

## Consequences

- Workspace membership stays an **explicit list** (P0: the five existing
  packages; `crates/chess-core`, `chess-models`, `game-server` appended one
  per phase, each with its manifest). Rationale: `crates/chess-core` has no
  `Cargo.toml` today, so a `crates/*` glob would match a manifest-less
  directory — Cargo's glob behaviour for such entries is an implementation
  detail we choose not to rely on. Explicit entries are self-documenting
  and every addition is a reviewable one-liner.
- `Cargo.lock` gets committed (never existed — first `cargo` run creates it;
  Phase 0).
- Risk: one more crate to keep consistent; accepted as the minimum clean
  split. No `storage/`, `auth/`, `matchmaking/`, or `engine-uci/` crates are
  created now — they are modules, promoted only if evidence demands.