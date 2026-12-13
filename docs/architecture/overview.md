# Online Chess — Architecture Overview

> Status: **Proposed — rev. 2** (post architecture review; awaiting approval)
> Date: 2026-12-08 · Rust toolchain: 1.100.1 · Dioxus: 0.7.10
> Companions: [multiplayer.md](multiplayer.md),
> [implementation-roadmap.md](implementation-roadmap.md),
> [platform-support.md](platform-support.md), [decisions/](decisions/),
> [review-notes.md](review-notes.md) (corrections, open items, approvals)

Entry point for the architecture. Companion docs carry protocol detail,
phasing, platform matrix, ADRs, and the review record.

**Evidence convention.** Every technology claim is one of:

- **(V)** verified against crates.io / docs.rs / GitHub / actual crate source
  on 2026-12-08 (exact version cited at point of use; full source list in
  review-notes.md),
- **(S)** a spike gate — a technical check that must pass before the item is
  implemented,
- **(A)** a design choice / assumption — not a claim about existing software.

No build of this repository had been performed at the time of this
inspection (no `Cargo.lock` existed); nothing below claims otherwise.
(Phase 0–1 have since built and tested the workspace — see the update
note in §1.)

---

## 1. Verified current repository state

Inspected 2026-12-08 **(V — repo inspection)**. The repository is an
unmodified `dx new` fullstack workspace with one addition:

```text
online-chess/
├── AGENTS.md                  # Root engineering guidelines (Dioxus 0.7 + chess)
├── README.md
├── Cargo.toml                 # Workspace: packages/{ui,web,desktop,mobile,api}
├── clippy.toml                # Dioxus template lint config (await-holding locks)
├── crates/
│   └── chess-core/
│       └── AGENTS.md          # Chess-core guidelines ONLY — no Cargo.toml, no src/
├── packages/
│   ├── api/                   # Shared fullstack server functions (echo only)
│   ├── ui/                    # Shared components (Hero/Navbar/Echo) + AGENTS.md
│   ├── web/                   # Web entry point (Router, Home/Blog views)
│   ├── desktop/               # Desktop entry point
│   └── mobile/                # Mobile entry point (Android/iOS shared crate)
└── prompts/                   # Development prompt suite (00–03 + areas)
```

Notable facts:

- **No `Cargo.lock`** — never resolved/built. Phase 0 produces and commits one.
- **No CI, no tests, no domain code.** Platform crates hold template
  Home/Blog views; `api` holds a single `echo` server function.
- `crates/chess-core/` is a guidelines-only directory — **not a workspace
  member**, no manifest.
- Feature wiring **(V — manifests):** platform crates depend on `ui` +
  `dioxus` (`fullstack`+`router`); `ui` → `api`; each platform has
  `{web,desktop,mobile}` + `server` features; `ui/server → api/server`.
- `dioxus` is `0.7.10` in `[workspace.dependencies]`; latest stable `0.7.10`
  **(V — crates.io, 2026-07-30)**. See ADR-0007.

**Update (Phase 0–1 complete, 2026-12-13).** The snapshot above is the
historical 2026-12-08 inspection; it is superseded where noted. The
repository now has a committed `Cargo.lock`; `crates/chess-core/` is a
workspace member with a full pure-Rust implementation (facade over
`cozy-chess 0.3.4` per ADR-0002): board/movegen, `GameHistory` +
`RepetitionKey`, draw rules and claims, SAN/UCI/FEN notation, and the
`ChessGame` domain aggregate (M5). The `shared-state-spike` crate was
removed at M1 close-out (decision D7; evidence preserved in
`PHASE_0_REPORT.md` and Git history). Phase 1 evidence:
`PHASE_1_REPORT.md`. Platform crates still hold template views; no
multiplayer/backend work exists yet (Phase 2+).

### Server-dependency responsibilities (reconciled)

- **`packages/api`** owns the **server-function layer**: `#[post]`/`#[get]`
  definitions and client stubs. Under its `server` feature, function bodies
  call into `game-server`. It does *not* own the listener, router, or WS route.
- **`packages/web`** owns the **server composition root** under its `server`
  feature: config loading, the custom `axum::Router`, the Dioxus mount, the
  WS route, shared `AppState` construction (§5), and `main()`. It depends on
  `game-server` + axum + tokio.
- `packages/desktop`/`mobile` are client-only composition roots (their
  `server` features exist as template scaffolding for dev SSR).

### Crates (current → target)

| Crate | Role today | Role in target architecture |
|---|---|---|
| `packages/web` | Web entry, Router, views | Web client **and server host** (ADR-0001) |
| `packages/desktop` | Desktop entry | Desktop client |
| `packages/mobile` | Mobile entry (Android/iOS) | Mobile client |
| `packages/ui` | Shared Dioxus components | Shared chess UI (board, pieces, controls) |
| `packages/api` | Shared server functions | Server functions + shared client game API |

Proposed new crates (ADR-0003) — completes the existing `crates/` directory:

| Crate | Role |
|---|---|
| `crates/chess-core` | Pure chess rules + game-history management behind a facade over the approved rules library (ADR-0002) |
| `crates/chess-models` | Shared serializable domain/protocol types (DTOs, events) |
| `crates/game-server` | Authoritative sessions, protocol, repositories, **optional** AI-opponent module (ADR-0008) |

No other new crates. No speculative `storage/`, `auth/`, `engine/`, or
`infra/` crates — those are modules inside `game-server` until proven
otherwise.
---

## 2. System context

```mermaid
graph TB
    subgraph Clients
        W[Web browser WASM client]
        D[Desktop app Linux / Windows]
        M[Mobile app Android / iOS]
    end

    subgraph Server["Single server process (ADR-0001)"]
        AX[Axum 0.8 router]
        DX[Dioxus fullstack SSR + server functions]
        WS[WebSocket game endpoint /ws/game]
        GS[Game-server sessions, clocks, matchmaking]
        EN[AI-opponent module, optional]
        REPO[(Repository adapters file / PostgreSQL)]
    end

    EP[Arasan engine process UCI, optional, server-side]

    W -->|HTTPS| AX
    W -->|WSS| AX
    D -->|HTTPS/WSS| AX
    M -->|HTTPS/WSS| AX
    AX --> DX
    AX --> WS
    WS --> GS
    DX --> GS
    GS --> REPO
    EN -.->|spawn + UCI stdio| EP
```

One process hosts:

1. **Dioxus fullstack** — SSR, hydration, server functions (§5 documents the
   exact injection mechanism).
2. **A custom axum router** with the Dioxus application mounted as a *fallback*
   via `DioxusRouterExt::serve_dioxus_application()` **(V — dioxus-server
   0.7.1 source, `src/server.rs`)**, plus `/ws/game`, `/healthz`, and future
   REST routes.
3. **`game-server` logic** — in-process game session tasks.
4. *(Optional, later phase)* the **AI-opponent module**, which spawns and
   supervises an Arasan UCI child process (ADR-0008). The engine is a
   capability of the game layer, never a dependency of chess rules.

Single-server recommendation; split-process alternative evaluated in
ADR-0001. Horizontal scaling is designed for but not built (multiplayer.md
§9; review-notes.md §7).

---

## 3. Crate dependency graph (target)

```mermaid
graph BT
    CH[crates/chess-core pure rules facade]
    CM[crates/chess-models DTOs + protocol messages]
    GS[crates/game-server sessions + protocol + repos + optional AI module]
    API[packages/api server fns + shared client API]
    UI[packages/ui shared Dioxus components]
    WEB[packages/web]
    DESK[packages/desktop]
    MOB[packages/mobile]

    CM --> CH
    GS --> CH
    GS --> CM
    API --> CH
    API --> CM
    API -. server feature .-> GS
    UI --> CH
    UI --> CM
    UI --> API
    WEB --> UI
    WEB --> API
    DESK --> UI
    DESK --> API
    MOB --> UI
    MOB --> API
```

> Convention: every arrow points **source → dependency** (`A --> B` reads
> "A depends on B"). The dotted edge is feature-gated: `packages/api`
> depends on `game-server` **only** under its `server` feature; client
> builds never see `game-server`.

### Dependency direction rules

1. **`chess-core`** depends only on the approved rules library (ADR-0002 —
   proposed: `cozy-chess`, MIT) plus optional `serde`. No Dioxus, no axum, no
   persistence, no WebSocket transport, no async runtime, **no AI engine**.
   Usable on every target incl. `wasm32-unknown-unknown` **(S — Phase 0/1
   build check; cozy-chess is `no_std`-compatible pure Rust with no C deps,
   V — docs.rs, but not yet compiled here)**.
2. **`chess-models`** depends on `chess-core` + `serde`: wire/DTO types both
   sides share. Prevents `chess-core` becoming an infrastructure dump and
   prevents an `api` ↔ `game-server` cycle.
3. **`game-server`** depends on `chess-core` + `chess-models` + tokio/axum
   and the storage adapters. **Server-only.** Contains the optional
   `ai-opponent` module; the engine is invoked through a project-owned
   `Engine` abstraction (§7), never linked into or required by `chess-core`.
4. **`packages/api`** depends on `chess-core` + `chess-models` always; on
   `game-server` only under its `server` feature (pattern documented in
   `packages/api/README.md`).
5. **`packages/ui`** depends on `chess-core`, `chess-models`, `api`. Never
   `game-server`, never platform crates, never `web_sys`.
6. **Platform crates** compose `ui` + `api` + platform-specific deps.
7. No cycles. Checked per-feature in CI.

### Facade rule (chess-core)

`chess-core`'s **public API exposes only project-owned types**
(`Position`, `Square`, `Piece`, `Color`, `Move`, `San`, `GameResult`,
`GameStatus`, errors). Third-party rules-library types stay in private
modules; conversion happens at the boundary. The facade test suite doubles
as a conformance suite, making a backend swap a contained change. Full
option analysis: ADR-0002.

### Why `chess-models` exists

- `chess-core` must stay rules-only (root + crate AGENTS.md).
- Protocol types must be usable by `game-server` without Dioxus, and
  `game-server` must not depend on `api` (inversion; `api` server functions
  call `game-server` ⇒ cycle).
- `chess-models` was already recommended in the project README — not new.

---

## 4. Domain model

Core concepts (wire shapes live in `chess-models`):

| Concept | Description |
|---|---|
| `GameId`, `UserId`, `ConnectionId` | Newtype identifiers (UUIDv7 games; monotonic per-game `server_seq`) |
| `Position` | Facade type: board + side-to-move + castling rights + ep square + halfmove/fullmove counters |
| `GameHistory` | **Position history** managed with the game: Zobrist hash per ply over the normalized `RepetitionKey` (placement + side to move + castling availability + en-passant availability only where a legal en-passant capture exists — multiplayer.md §5.7), halfmove clock, move list. *A current board position alone is NOT sufficient* — repetition rules require prior-position hashes |
| `Move` | Facade move; wire form UCI (+promotion); SAN derived |
| `GameEvent` | Append-only authoritative event; per-game `server_seq: u64` (multiplayer.md §5.2) |
| `GameStatus` | Waiting / Active / Finished (+result) / Aborted |
| `TimeControl`, `Clock` | Server-authoritative clocks (multiplayer.md §6) |
| `PlayerSeat` | White / Black / Spectator, bound to authenticated `UserId` |
| `GameRecord` | Persisted finished game: players, moves, result, clocks, metadata |
| `Session` | Authenticated user session |

### Draw rules — claimable vs automatic

The rules library provides *components* (hashing, move generation, status
helpers); **history management and rule policy are application-owned**:

| Rule | Kind | Behavior |
|---|---|---|
| Threefold repetition | **Claimable** | Ends the game **only on a granted claim** (standard FIDE — it is not automatic). Two claim modes: (a) **current position** — the same `RepetitionKey` position (placement + side to move + castling availability + en-passant availability *only where an en-passant capture is legally available* — a FEN en-passant square with no legal capture does not distinguish positions) has already occurred 3×; (b) **intended move** — the claimer's intended legal move would produce the 3rd occurrence. Per FIDE §9.5.2 a **correct claim ends the game immediately and the intended move is NOT played** (recorded as claim metadata; `pos_version` unchanged); a wrong claim with a legal intended move **plays that move** and the opponent gains +2 min (§9.5.3, via the persistent penalty ledger — multiplayer.md §5.7). Evaluation replays the intended move into a *copy* of `GameHistory`; authoritative state mutates only on the outcomes defined in multiplayer.md §5.7 |
| Fifty-move rule | **Claimable** | Halfmove clock ≥ 100 (50 moves without pawn move/capture) ⇒ claimable (FIDE §9.2) — same current-position and intended-move claim modes, same grant/penalty semantics as threefold |
| Fivefold repetition | **Automatic** | 5× ⇒ immediate draw (no claim needed) |
| Seventy-five-move rule | **Automatic** | Halfmove clock 150 ⇒ draw — **checked after checkmate**: if the move delivers mate, mate wins |
| Dead position | **Automatic** | **Recognized dead-position cases covered by the MVP** (FIDE 5.2.2): K v K, K v K+B, K v K+N, K+B v K+B (same bishop colour) — no sequence of legal moves can deliver mate |

**Dead position vs insufficient-material heuristics.** The four listed
configurations are the **recognized dead-position cases the MVP covers** —
not an exhaustive material-only implementation of FIDE Article 5.2.2. The
article also states the *general principle* (a position is dead if mate is
impossible by any possible sequence of legal moves), which is undecidable in
general and is not claimed here. A **true dead position** (mate impossible
for any legal continuation — the four listed cases) ends the game
automatically; **material heuristics** do not prove death — e.g. K+N+N v K,
where mate is *possible* with cooperation, is not an automatic draw and the
game continues (resolution by later claim/adjudication is backlog). MVP:
exactly the four recognized cases terminate automatically.

**Precedence rule (must be an explicit test):** after each move evaluate in
order: (1) checkmate/stalemate — game over; (2) automatic draws (fivefold,
75-move, dead position); (3) set claimable flags (threefold, fifty-move —
flags mark claims *available*; they never end the game by themselves).
Mate takes precedence over the 75-move rule when both conditions arise from
the same move (e.g., the 75th move delivers mate). Player claims of
threefold/fifty-move are evaluated **on demand** (multiplayer.md §5.7;
FIDE Articles 9.2, 9.3, 9.5): current position or the position after the
claimer's intended legal move, simulated on a copy of `GameHistory` — on a
**correct** claim the game is drawn and the intended move is **not played**
(§9.5.2); on an **incorrect** claim with a legal intended move the move is
played and the opponent gains +2 min (§9.5.3). cozy-chess's `Game Status`
enum records a v0.3.3 fix for exactly this precedence (V — CHANGELOG), but
we verify through the facade, not trust the enum.

### Authoritative state machine (server)

```mermaid
stateDiagram-v2
    [*] --> Waiting: created / matchmaking hit
    Waiting --> Active: second player joins and starts
    Active --> Active: accepted move / clock tick
    Active --> Finished: mate, stalemate, auto draw, timeout, resign, agreement
    Active --> Aborted: both disconnect / cancellation window
    Waiting --> Aborted: creator leaves
    Finished --> [*]
```

Clients send **intents**. Server validates membership → turn → status →
legality (`chess-core`) → appends event → persists → broadcasts
(multiplayer.md §5).
---

## 5. Shared server application state

The WS path and the server-function path must operate on the **same
`GameRegistry` in the same process**. Verified mechanism from dioxus-server
**0.7.1 source** (`src/server.rs`, `src/config.rs`, `src/serverfn.rs`) — not
an invented API **(V)**:

```text
packages/web (server composition root, feature = "server")

  let state = Arc::new(AppState {
      registry:  GameRegistry::new(),          // shared by every path
      config:    AppConfig::from_env()?,       // validated at startup
      repos:     Repositories::from_config()?, // file or PG adapter
      tickets:   TicketStore::new(),           // single-use WS tickets
  });

  // 1. Dioxus context: same Arc handed to SSR root AND server functions
  let ctx = state.clone();
  let serve_cfg = ServeConfig::new()
      .context_providers(Arc::new(vec![
          Box::new(move || Box::new(ctx.clone()) as Box<dyn Any>),
      ]));

  // 2. Custom axum router; Dioxus mounted as fallback
  let router = axum::Router::new()
      .route("/ws/game", get(ws_upgrade))     // handler: State<Arc<AppState>>
      .route("/healthz", get(healthz))
      .serve_dioxus_application(serve_cfg, App);
```

How each path reaches the shared state:

| Path | Mechanism (verified) |
|---|---|
| Custom routes (`/ws/game`, `/healthz`) | `State<Arc<AppState>>` extractor on our own router |
| WebSocket upgrade handler | Same `State` — a plain axum route on the same router |
| Dioxus server functions | `ServeConfig::context_providers(...)` — `render_handler` inserts providers into the VDom via `insert_any_root_context` (src/server.rs), and the `ServeConfig::context_providers` doc states context is provided "to the root **and server functions**" (src/config.rs). Server functions retrieve it with `consume_context::<Arc<AppState>>()` |
| SSR root component | Same `context_providers` (inserted into the VDom per render) |
| GameRegistry / repositories | Held **inside** `AppState`; sessions receive `Arc` clones at creation |

Caveats recorded honestly:

- Providers are invoked per render/request; cloning an `Arc` each time is fine.
- The docs.rs build for dioxus-server 0.7.x failed, so this is sourced from
  the **actual 0.7.1 crate source** (crates.io tarball) — stronger evidence
  than docs. A 30-minute **spike (S-S1, Phase 0)** still confirms end-to-end:
  a server function reading `consume_context` returns data seeded by a WS
  handler on the same `Arc`.
- `serve_dioxus_application` returns `Router<()>` (state erased internally);
  our stateful routes are attached before the fallback — no conflict.
---

## 6. Frontend architecture

Follows `packages/ui/AGENTS.md`:

- **Board interaction contract** (renderer-independent):

  ```text
  BoardView       — presentation: squares, pieces, highlights, orientation
  BoardController — interaction state: selection, drag ghost, legal
                    destinations, promotion prompt, pending network move
  MoveSource      — unified intents: Click { from, to } | DragDrop { from, to }
  ```

  Both input paths funnel into one `submit_move(from, to, promotion)`;
  `chess-core` validates locally (optimistic apply) and `game-server`
  validates authoritatively (multiplayer.md §5). No duplicated rules in UI
  handlers.

- **Optimistic state:** on submit, the board applies the move locally and
  stores the pre-move snapshot; server rejection (error event) or a server
  `seq` mismatch rolls back and resyncs (multiplayer.md §5.5). UI state is
  separate from authoritative state.
- **Renderer seam:** `BoardRenderer` (ADR-0004). MVP ships the 2D DOM
  renderer (CSS grid + pointer events, no HTML5 drag-and-drop); the 3D Bevy
  renderer implements the same seam later and the 2D stays permanently.
- **Client connection:** one `GameConnection` state machine per platform
  (connect → hello → sync → live → resync/reconnect), driven by signals;
  platform code supplies only the transport (WSS URL, ticket fetch).

---

## 7. Engine abstraction and AI boundary

The AI opponent is an **optional capability** of `game-server`
(`ai-opponent` module), never a dependency of `chess-core` or
`chess-models`. Project-owned API (proposal; final names at implementation):

```text
EngineConfig       — binary path/args, time limits, book/tablebase toggles
EngineDifficulty   — skill/threads/depth/own-time knobs mapped per engine
EngineRequest      — new game | position + side | go (time budget) | quit
EngineResponse     — best move (UCI) | info lines | error
Engine (trait)     — async lifecycle: spawn/supervise, request/response,
                     kill/restart on timeout or protocol stall
```

Rules of the boundary:

1. The **AI never validates multiplayer moves.** Server-side `chess-core`
   remains authoritative; the AI's suggested move is looked up in the
   server's legal move set before acceptance (illegal ⇒ internal error,
   logged, engine recycled).
2. Engine processes are **supervised child processes** (spawn pool,
   per-game isolation, output timeouts, kill/restart policy).
3. `EngineDifficulty` is per-user/per-game config applied by the game
   session, not by the rules layer.
4. Full candidate analysis (Arasan vs others; server-only vs desktop
   process vs WASM vs remote service; license obligations incl. the
   "server-only use does not remove distribution obligations" point):
   **ADR-0008**.

---

## 8. Persistence, authentication, observability

### 8.1 Persistence (detail: ADR-0005, multiplayer.md §7)

| Data | Durability | MVP provider | Later |
|---|---|---|---|
| Users, sessions | Durable | File | PostgreSQL |
| Completed games + event history | Durable | File | PostgreSQL |
| Active game event log (recovery) | Durable | File (append-only JSONL) | PostgreSQL |
| Matchmaking queue, presence | Ephemeral | In-memory | Redis |
| Cross-instance event relay | Ephemeral | n/a (single node) | Redis pub/sub |

Repository traits (`UserRepository`, `SessionRepository`, `GameRepository`,
`MatchmakerRepository`) in `game-server`; adapters chosen by validated
config. File provider: single writer per game (tokio mutex), atomic
temp+fsync+rename writes (POSIX procedure incl. parent-directory fsync —
ADR-0005 §2), format-version header, framed envelope records (length +
CRC-32 verified; read-only validation on recovery — **any incomplete
trailing envelope is preserved byte-for-byte and the game is quarantined**;
complete invalid envelopes (class B) and chain/semantic inconsistencies
(class C) also fail with the log preserved; no automatic truncation occurs
under the initial file-backend policy). **Redis is ephemeral-only** — never
a durability strategy for game data. Provider switching is an explicit,
checksummed operator migration; providers refuse foreign layouts (no silent
overwrite).

**Durability guarantee (stated exactly):** an operation envelope
(multiplayer.md §7.3 — one persisted unit, possibly several events, e.g.
outcome D's `move` + `draw_claim_failed`) is fsync'd/committed *before*
its acknowledgement reaches the client, so ack ⇒ whole operation durable —
and broadcast happens after the same persistence point. Nothing stronger
is claimed: no group commit; all-or-nothing visibility of multi-event
operations comes from envelope framing (file) / single transaction (PG),
not fsync alone, and a crash between persistence and broadcast is
recovered by clients via `server_seq` resynchronization.

### 8.2 Authentication (detail: ADR-0006, multiplayer.md §4)

- Passwords: Argon2id. Sessions: opaque token in `HttpOnly`/`Secure`/
  `SameSite=Lax` cookie; server-side session rows.
- Web: cookies ride along on server functions and the WS upgrade.
- Desktop/mobile WebViews: **single-use WS ticket** fetched via authenticated
  server function, presented once during the upgrade, consumed atomically
  (TTL ~30 s, one-shot); identity bound server-side to the connection.
  Client-supplied identity in messages is never trusted (hello is for join +
  sync only). Ticket log-exposure mitigation: multiplayer.md §4.4.

### 8.3 Observability

`tracing` + spans per connection/command (`game_id`, `user_id`, `cmd_id`,
`server_seq`); `ServerFnError` for API errors; typed `GameCommandError` mapped to
protocol errors; startup-validated config (fail fast); `GET /healthz`.

---

## 9. Asset pipeline (later phases)

- SVG backgrounds/piece sets are static assets; **custom SVG import is
  sanitized server-side** (allow-listed elements/attrs, no scripts/external
  refs, size caps) before storage.
- GLB/glTF packs: server-side validation (size, material/mesh budget),
  per-provider storage, on-demand client download with local cache.
- Boundaries exist before 3D (P8) so the storage/renderer seams are stable.

---

## 10. Decision index

| ADR | Decision | Status |
|---|---|---|
| [0001](decisions/0001-single-axum-server.md) | Single axum server; Dioxus mounted via `DioxusRouterExt` | Proposed |
| [0002](decisions/0002-chess-rules-library.md) | Chess rules library: `cozy-chess 0.3.4 (MIT)` behind facade | **Approved — 2026-12-12** |
| [0003](decisions/0003-crate-layout.md) | Add `chess-core`, `chess-models`, `game-server` | Partially implemented — `chess-core` landed in Phase 1; `chess-models`/`game-server` pending (P3) |
| [0004](decisions/0004-rendering-strategy.md) | 2D DOM first; Bevy 3D gated behind renderer seam (P8) | Proposed |
| [0005](decisions/0005-persistence.md) | Repo traits; file MVP → PostgreSQL; Redis ephemeral | Proposed |
| [0006](decisions/0006-protocol-and-auth.md) | Versioned JSON protocol; upgrade-time auth (cookie/ticket); seq semantics | Proposed |
| [0007](decisions/0007-dioxus-version.md) | Dioxus version strategy (0.7.1 vs 0.7.10) | Proposed |
| [0008](decisions/0008-ai-opponent-engine.md) | AI opponent engine: Arasan 26.1 as server-side UCI process | **Proposed — requires explicit owner approval (license + engine)** |

**Approval-required decision:** ADR-0008 (AI engine / license question) must not be assumed approved. All others are standard proposals or approved (ADR-0002). See
[review-notes.md](review-notes.md).