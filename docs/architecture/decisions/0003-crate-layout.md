# ADR-0003 — Crate Layout: `chess-core`, `chess-models`, `chess-protocol`, `game-server`

- **Status:** **Approved — 2026-12-14** (explicit project-owner approval
  of **rev. 3**; satisfies the architecture-decision gate for P3-M1)
- **Date:** 2026-12-08 (rev. 3: 2026-12-14; approval recorded 2026-12-14)
- **Supersedes:** rev. 1 (2026-12-08) — three-crate layout; `chess-models`
  depended on `chess-core` and owned wire types.
- **Authoritative contract:** `docs/architecture/multiplayer.md` rev. 10 §2
  (crate boundaries) and §4.6 (protocol tooling). Where this ADR and
  `multiplayer.md` disagree, `multiplayer.md` wins. (Stage 2.5: reference
  updated from rev. 4 to rev. 5; Stage 2.6: rev. 5 → rev. 6; Stage 2.7:
  rev. 6 → rev. 7; Stage 2.9: rev. 7 → rev. 8; Round 46: rev. 8 → rev. 9;
  Round 50: rev. 9 → rev. 10 —
  reference-only; the crate
  boundaries themselves are unchanged; §14A D-3 assigns the three deferred
  types (`GameSummary`/`GameRecord` → `chess-models`, `ConnectionId` →
  `game-server`) — **owner-approved 2026-12-15** (review-notes round 45);
  the fold-in into this ADR is deferred to its next revision.)

## Context

The workspace has `packages/{web,desktop,mobile,ui,api}` and
`crates/chess-core` (manifest present since Phase 0; it previously existed as
guidelines-only — the stale "no manifest" claim in rev. 1 and in
`implementation-roadmap.md` is obsolete). The root AGENTS.md prescribes
logical separation (chess core, shared models, UI, frontend, backend,
infrastructure) and says: *"Adapt these responsibilities to the actual
generated workspace. Do not create unnecessary crates."*

Phase 2 consolidation (transcript §Phase 2; `multiplayer.md` rev. 8; the
crate-boundary content was fixed at rev. 3 and unchanged since) adds two
constraints that rev. 1 could not anticipate:

1. The wire protocol is **Protobuf** (ADR-0006 rev. 4): generated message
   types must be importable by browser clients without pulling in
   `chess-core`, `axum`, `sqlx`, or any server dependency.
2. `chess-models` must stay **independent of `chess-core`** so that DTOs
   (profiles, lobbies, results) do not transitively drag the rules crate —
   and the rules facade — into client bundles that only need shapes.

## Decision

Add exactly **four** crates to the existing workspace. Membership stays an
**explicit list, not globs**:

```toml
[workspace]
members = [
  "packages/api", "packages/desktop", "packages/mobile",
  "packages/ui", "packages/web",
  # appended per phase, one explicit entry + manifest each:
  # "crates/chess-core",     (present — Phase 0)
  # "crates/chess-models",   (P3-M1)
  # "crates/chess-protocol", (P3-M1)
  # "crates/game-server",    (P3-M2)
]
```

Dependency graph (arrows = "depends on"):

```mermaid
graph TD
  ui[packages/ui] --> core[crates/chess-core]
  ui --> models[crates/chess-models]
  ui --> proto[crates/chess-protocol]
  api[packages/api] --> ui
  api --> models
  api --> proto
  api --> server[crates/game-server]
  web[packages/web] --> server
  server --> core
  server --> models
  server --> proto
  models -. no dependency on .-> core
```

| Crate | Depends on | Contents |
|---|---|---|
| `crates/chess-core` | approved rules library (ADR-0002: cozy-chess 0.3.4 behind a facade), (serde opt) | `ChessGame`, move application, legal-move/check/mate/stalemate/castling/en-passant/promotion, FEN, PGN (P9 backlog — deferred per D4c), SAN/UCI, perft/tests. **Never** re-exports wire types. |
| `crates/chess-models` | serde only — **no `chess-core` dependency** | DTOs & shared domain shapes: identifiers (`GameId`, `PlayerId`), lifecycle state, seats, draw-offer state, game records/summaries, snapshots, results, and the invitation-token newtype (`InvitationToken` — single-use game-join secret, multiplayer.md §9.6; P3-M1 shape, owner-approved decision #5). Pure data — no time-control descriptors (clocks excluded, multiplayer.md §13). |
| `crates/chess-protocol` | prost only — **no internal dependencies** | Generated Protobuf types from `proto/*.proto` (`ClientMessage`, `ServerMessage`, `CommandAck`, `GameEvent`, `Snapshot`, `Error` envelope), built by `prost-build` in `build.rs`. Importable by any client crate. |
| `crates/game-server` | chess-core, chess-models, chess-protocol, axum, tokio, sqlx (feat) | `GameRegistry`, per-game session tasks, command pipeline, `security` module (`SessionVerifier`/`AuthProvider` abstraction, ADR-0009), repository traits + file/PG adapters, WS handler, **all conversions** between core types and protocol/models types. No matchmaker (excluded, multiplayer.md §13). |

Wiring rules (from `multiplayer.md` rev. 10 §2; unchanged since rev. 3):

- `packages/ui` may depend on `chess-core`, `chess-models`, and
  `chess-protocol`. It must **never** depend on `game-server`.
- `packages/api` keeps `game-server` under its `server` feature; browser
  bundles never compile `game-server`.
- **All conversions** (`ChessGame`/`Move`/FEN ↔ protobuf messages ↔
  models DTOs) live in `game-server` (or `api` server functions). No
  conversion logic in `chess-core`, `chess-models`, or `chess-protocol`.
- `.proto` files live in `chess-protocol/proto/`; generated Rust types are **committed** and
  diff-checked in CI (protobuf-check job). `protoc` is a build requirement
  in dev + CI, not vendored; exact version pinned in the P3-M1 build doc —
  owner-approved decision #2: latest stable `protoc` at P3-M1 start
  (`multiplayer.md` §4.6, §14).

## Why not other layouts

- **No `chess-protocol` (generated types inside `game-server` or `api`)**:
  browser clients would need a server crate on their dependency graph, or
  Dioxus fullstack machinery to obtain wire types. Splitting keeps clients
  depending on `prost`-only types.
- **`chess-models` depending on `chess-core` (rev. 1)**: drags the rules
  facade into every consumer of DTOs, and couples wire/domain shapes to a
  third-party rules crate's release cadence. Reversed in rev. 2: models are
  pure data; the core↔models bridge is `game-server`'s job.
- **No `chess-models` (types in `chess-core`)**: pollutes the rules crate
  with wire concerns and forces `serde` everywhere; violates
  `crates/chess-core/AGENTS.md` scope rules.
- **No `chess-models` (types in `api`)**: `game-server` would need to depend
  on `api` (Dioxus fullstack crate) — wrong direction, drags Dioxus into
  server session logic, and `api`'s server functions already depend on
  `game-server` ⇒ cycle.
- **No separate `game-server` crate (modules inside `api`)**: `api` is
  compiled for clients too; feature-gating an entire session runtime inside
  a Dioxus crate is fragile and hurts testability (session tests would need
  the full Dioxus feature graph).
- **`crates/` vs `packages/`**: `crates/` already exists for chess-core and
  signals "not a dioxus package"; new pure-Rust crates join it. Template
  structure otherwise preserved.

## Consequences

- Workspace membership stays an **explicit list**; every crate addition is a
  reviewable one-liner. Rationale for avoiding `crates/*` glob (rev. 1:
  manifest-less directory hazard) no longer applies — all three new crates
  ship with manifests — but the explicit list is kept for consistency and
  self-documentation.
- `chess-core` already has a manifest and `Cargo.lock` is committed; the
  rev. 1 "never existed" note is obsolete and removed.
- One more crate (`chess-protocol`) to keep consistent; accepted because it
  is the only way clients obtain generated wire types without server deps.
- `chess-models` gaining a `chess-core` dep later (if ever needed) is a
  deliberate, reviewable change — not an accident of module placement.
- No `storage/`, `auth/`, `matchmaking/`, or `engine-uci/` crates are
  created — they are modules (`game-server::security` for the auth
  abstraction, ADR-0009), promoted only if evidence demands.

## Revision history

- **rev. 1 (2026-12-08):** three crates (`chess-core`, `chess-models`,
  `game-server`); `chess-models` depended on `chess-core`; wire types
  (envelopes, events, snapshots) lived in `chess-models`.
- **rev. 2 (2026-12-13):** Phase 2 consolidation. Add `chess-protocol`
  (prost-only, generated from committed `.proto`); reverse
  `chess-models`→`chess-core` dependency (models become pure data);
  centralize all conversions in `game-server`; align with
  `multiplayer.md` rev. 3 §2. Status remains Proposed / Pending Owner
  Approval.
- **rev. 3 (2026-12-14):** Owner decisions recorded (`multiplayer.md` rev. 4
  §14, review-notes round 19). `chess-models` contents gain the
  `InvitationToken` newtype (single-use game-join secret, `multiplayer.md`
  §9.6 — owner-approved decision #5; P3-M1 shape). protoc pinning policy
  approved (decision #2: latest stable at P3-M1 start). Aligned with
  `multiplayer.md` rev. 4 and ADR-0006 rev. 4. Status remains Proposed /
  Pending Owner Approval.
- **Approval (2026-12-14):** the project owner explicitly approved
  **rev. 3** (crate layout, dependency rules, `InvitationToken` in
  `chess-models`, protoc-pinning note). No technical content changed and
  no revision bump: rev. 3 is the approved revision. This approval
  satisfies the P3-M1 architecture-decision gate (together with ADR-0006
  rev. 4); recorded in review-notes round 21.
- **Rev. 3 note (2026-12-14, Stage 2.5):** authoritative-contract reference
  updated (`multiplayer.md` rev. 4 → rev. 5; the crate-boundary content
  itself unchanged — §2/§4.6 did not change between revs. 3 and 5).
  `multiplayer.md` §14A D-3 (Stage 2.5 *proposal*, not owner-approved)
  assigns the three deferred types (`GameSummary`/`GameRecord` →
  `chess-models`; `ConnectionId` → `game-server`); if the owner approves
  it, this ADR gains a rev. 4 recording the assignment. Recorded in
  review-notes round 24.
- **Rev. 3 note (2026-12-14, Stage 2.6):** authoritative-contract
  reference updated again (`multiplayer.md` rev. 5 → rev. 6; §2/§4.6 did
  not change between revs. 5 and 6 — Stage 2.6 touched §4.2–§4.5, §6.2/
  §6.4, §9.6, and §14A D-2/D-4/D-5, none of which alter the crate
  boundaries). No content change, no revision bump. Recorded in
  review-notes round 25.
- **Rev. 3 note (2026-12-15, Stage 2.7):** authoritative-contract
  reference updated again (`multiplayer.md` rev. 6 → rev. 7; §2/§4.6 did
  not change between revs. 6 and 7 — Stage 2.7 added §8.8 (CreateGame
  idempotency, implemented inside `game-server` + the §7.3 adapters), the
  §5.5 draw-decline transition, §4.4/§6 terminal-result delivery, and
  §9.6 wording fixes, none of which alter the crate boundaries). No
  content change, no revision bump. Recorded in review-notes round 26.
