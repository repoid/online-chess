# ADR-0006 — WebSocket Protocol and Authentication

- **Status:** Proposed (rev. 2 — resolves the ticket-auth contradiction and
  the seq/idempotency semantics)
- **Date:** 2026-12-08
- **Companion:** [multiplayer.md](../multiplayer.md) (full protocol detail);
  full wire shapes live in `chess-models`.

## Context

Two entry paths reach game state: Dioxus server functions and the game
WebSocket. rev. 1 described ticket authentication *both* at HTTP upgrade
time and via a first-message identity exchange — a contradiction. rev. 2
resolves it and pins every sequence semantic.

## Decisions

### D-1. Transport and framing

- Plain **axum 0.8 WebSocket route** `GET /ws/game` (ADR-0001 option A),
  JSON envelopes (`v`, `type`, `id?`, `body`), message set:
  `hello | cmd | ping` (client→server) and
  `welcome | event | ack | snapshot | pong | error` (server→client).
- `axum::extract::ws` provides the upgrade and tungstenite types — **no
  direct `tokio-tungstenite` dependency is needed in `game-server`** for
  serving (reconciles the 0.28/0.30 version question: 0.28 is dioxus-server's
  internal dep; a *dev*-dependency on tokio-tungstenite may be added for the
  E2E test clients only). Rejected: Dioxus fullstack stream helpers
  (one-directional ergonomics, no upgrade-time ticket hook, tighter coupling
  to the Dioxus client API); msgpack/binary framing (JSON is debuggable,
  fine at chess message rates; revisit only on measured load).

### D-2. Authentication happens at upgrade, atomically

- Web: session **cookie** on the upgrade request. Desktop/mobile WebView:
  optional **single-use ticket** (`?ticket=`, TTL ~30 s, ≥128-bit random),
  issued by an authenticated server function, consumed via
  `remove_if_valid()` — one lookup, one removal; concurrent replay ⇒ exactly
  one winner, loser gets 401.
- Identity is **bound to the connection** server-side at upgrade.
- **`hello` carries no identity** — only `{ game_id?, last_seq }` (join +
  sync). Any client-supplied identity elsewhere is ignored.
- Log hygiene: `?ticket=` redacted in `/ws/game` access/span logs; residual
  risk (single-use + 30 s TTL) documented in multiplayer.md §4.1.
- Alternative rejected: first-message auth — worse (connection is live
  before identity exists; race windows; awkward error paths) with no upside.

### D-3. Sequences and idempotency

- Server event `seq`: per-game, monotonic from 1 — the resync anchor.
- `cmd_id`: client-generated UUID per command — idempotency key + ack
  correlation; exactly one ack (or protocol error) per command.
- Duplicate `cmd_id` in the per-session cache (last 256) ⇒ cached ack
  replayed, not re-executed. After eviction, semantic checks (turn/stale)
  reject the replay — at-most-once *application* always holds;
  replayed-success-ack holds only within cache lifetime. Documented
  honestly (multiplayer.md §5.5, §7.5).
- **Three versions** (round 6 — replaces the round-3 two-version wording;
  counting rule fixed in round 7):
  per-game **`server_seq`** (every persisted event, +1 each — resync
  anchor, ack watermark) vs per-game **`pos_version`** (chess position
  only: +1 iff a move is applied, so it equals the applied-move count;
  terminal/status/penalty events never increment it) vs per-game
  **`game_version`** (non-position game state only: **+1 per committed
  logical operation** iff its fold changes any non-position state —
  status, draw-offer state, penalty ledger — **at most +1 per operation
  envelope** however many non-position transitions it folds; pure moves
  do not increment it). Full definitions and the per-operation increment
  table: multiplayer.md §5.2; draw-claim outcome effects:
  §5.7. Stale `cmd` (`expected_pos != pos_version`, position-dependent
  kinds only) ⇒ `error(stale, {current triple})`; client rolls back
  optimistic state and resyncs by `server_seq` — no server-side
  auto-replay. An unrelated clock, presence, or penalty-ledger event
  (advancing `server_seq`/`game_version`, not `pos_version`) never makes
  a pending move or claim stale. Acks for persisted operations carry
  post-operation
  `applied_server_seq`/`applied_pos_version`/`applied_game_version`;
  acks that persist nothing (outcome B, stale/illegal rejections) carry
  instead the **current, unchanged** triple
  (`current_server_seq`/`current_pos_version`/`current_game_version`) and
  no `applied_*` — the client distinguishes *rejected* from *stale* by
  error code and resyncs by delta when the triple is ahead of its
  watermark, without a forced snapshot (multiplayer.md §5.5);
  multi-event operations persist as one operation envelope with
  consecutive seqs (multiplayer.md §7.3).
- Snapshot-vs-delta decision and reconnection: multiplayer.md §5.3, §4.2–4.3.

### D-4. Identity model

- Argon2id password hashing; opaque session tokens in
  `HttpOnly/Secure/SameSite=Lax` cookies; server-side session rows.
- Guest accounts share the mechanism (flag + upgrade path). No JWTs:
  sessions are revocable server-side and cookies suffice same-origin; JWT
  adds expiry/rotation machinery without benefit here.

## Consequences

- Protocol is versioned from frame one (`v` field; unknown server→client
  types skipped) so v2 can evolve without breaking v1 clients.
- `chess-models` owns envelope/event/DTO types; `game-server` and clients
  share them without a cycle (ADR-0003).
- Ticket store, cookie session lookup, and log redaction are P3 work;
  per-platform cookie behavior is a P7 spike (platform-support.md).