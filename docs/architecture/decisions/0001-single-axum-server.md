# ADR-0001 — Single Axum Server Process; Dioxus Mounted via `DioxusRouterExt`

- **Status:** Proposed
- **Date:** 2026-12-08
- **Deciders:** project owner + Cline

## Context

The workspace is a `dx new` fullstack template. `dioxus serve` runs a
fullstack server that hosts SSR, server functions, and (in 0.7) has built-in
WebSocket utilities. The game needs a real-time WebSocket protocol on top of
the same application.

Verified facts:

- `dioxus-server` 0.7.x depends on `axum ^0.8.4` (normal dependency; also
  `tokio-tungstenite 0.28`, `tower`, `tower-http`). Dioxus fullstack **is**
  an axum application internally. (docs.rs/dioxus-server/0.7.10, 2026-07-30)
- `dioxus-fullstack` 0.7.x `server` feature enables `axum/ws` +
  `tokio-tungstenite` (crates.io metadata).
- The documented extension point is `DioxusRouterExt::serve_dioxus_application(
  ServeConfig::new(), App)`, which mounts the Dioxus app (server functions +
  SSR fallback) onto a user-owned `axum::Router`; `fullstack_address_or_localhost()`
  keeps `dx serve` proxying working. (docs.rs/dioxus-server/0.7.10)

## Options

**A. Single process** — custom axum Router in `packages/web`'s server binary:
Dioxus mounted as fallback, `/ws/game` + `/healthz` as first-class routes.
`game-server` runs in-process as tokio tasks.

**B. Two processes** — Dioxus fullstack server untouched; a separate
`game-server` binary owns WebSockets; clients talk to both; internal RPC
(server-function ↔ game-server) for authorization/join.

**C. Dioxus-only** — use Dioxus fullstack's built-in WebSocket helpers, no
custom axum router.

## Decision

**Option A.**

- Rationale: one deployable, one port, cookies shared trivially between
  server functions and WS upgrade, no internal RPC hop, `dx serve` still
  works through the documented proxy mechanism. Game sessions are in-process
  tasks, the simplest authoritative topology.
- Option C rejected: the built-in helpers are stream-oriented and tied to
  Dioxus fullstack's client API; we need symmetric command/event framing,
  per-game routing, tickets, and direct axum control. C also gives no room
  for `/healthz` or future REST without eventually doing A anyway.
- Option B rejected for MVP: real costs (internal auth/RPC, two
  deployments, split observability) with zero MVP benefit. It remains the
  natural evolution path if the game server ever needs isolation — the
  `game-server` crate is already a separate crate with a channel-based API,
  so extracting it to a process later is a packaging change, not a redesign.

## Consequences

- `packages/web` gains a `#[cfg(feature = "server")]` `main` that builds the
  axum router (this is the documented pattern; template currently relies on
  the CLI default main — verified during Phase 0 spike).
- Scaling seam preserved: `GameRegistry` and the documented distribution
  seams (multiplayer.md §11.2 — documented, not built); a future node split
  mirrors option B without code churn in session logic.
- Risk: coupling deploy lifecycle of UI and game server. Accepted for MVP.