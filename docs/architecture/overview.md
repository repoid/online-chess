# Online Chess — Architecture Overview

> Status: **Proposed — rev. 4** (Phase 2 consolidation; awaiting owner
> approval of the documents and the remaining ADRs — ADR-0003 rev. 3 and
> ADR-0006 rev. 4 approved 2026-12-14; the contract documents have since
> been reconciled to multiplayer.md rev. 8 / roadmap rev. 8 — Stages 2.5
> through 2.9 — subsequently to multiplayer.md rev. 10 / roadmap rev. 10
> (Round 49 persistence amendments, ADR-0005 rev. 4), and in Round 55 to
> multiplayer.md rev. 11 / roadmap rev. 11 / ADR-0005 rev. 5 (P3-M3.2
> transactional-outbox contract finalization — **documentation and plan only;
> P3-M3.2 implementation remains unauthorized**); and in **Round 65** the
> **OD-12 lifecycle/result invariant amendment** (`lifecycle_state IN (Finished,
> Archived) ⇔ result IS NOT NULL`) recorded **within multiplayer.md rev. 11 /
> ADR-0005 rev. 5 with no revision bump** — **documentation only; no
> `Finished → Archived` transition is implemented and P3-M3.2 remains
> unauthorized**), see §10 approval status)
> Date: 2026-12-13 (rev. 4: 2026-12-14 — records the owner-approved
> Phase 2 decisions of multiplayer.md §14) · Rust toolchain: 1.100.1 · Dioxus: 0.7.10
> Companions: [multiplayer.md](multiplayer.md) rev. 11,
> [implementation-roadmap.md](implementation-roadmap.md) rev. 11,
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

The repository has since been built and tested (Phases 0–1; see the update
note in §1); nothing below claims otherwise.

**Document status convention.** Documents in this repository fall into five
classes; where they appear to conflict, the earlier class wins:

1. **Authoritative** — [multiplayer.md](multiplayer.md) rev. 11 controls the
   Phase 2 server contract (protocol, sync, persistence, errors,
   deployment); rev. 4 was the authoritative revision through Stage 2.0,
   rev. 5 through Stage 2.5, rev. 8 through Stage 3.0 (rev. 9,
   2026-12-15), rev. 9 through Round 48, and rev. 10 through Round 50; its
   owner-approved decisions are preserved in every later revision.
2. **Supporting** — this overview,
   [implementation-roadmap.md](implementation-roadmap.md), and
   [platform-support.md](platform-support.md) elaborate the authoritative
   contract; they do not override it.
3. **ADRs** — [decisions/](decisions/): each carries its own status
   (Approved / Proposed). A *Proposed* ADR is not a decision until the
   owner approves it; where an ADR and multiplayer.md disagree,
   multiplayer.md wins (stated explicitly in the ADRs themselves).
4. **Historical requirement input** — `prompts/`: the original development
   prompts. Never normative; conflicting items carry supersession notices
   and are preserved for context, not deleted.
5. **Implementation report / review record** — `PHASE_*.md` reports and
   [review-notes.md](review-notes.md): past states of the work, written at
   their time. They are evidence, not specifications, and are corrected by
   later review rounds rather than rewritten.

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

Proposed new crates (ADR-0003 rev. 3) — completes the existing `crates/`
directory:

| Crate | Role |
|---|---|
| `crates/chess-core` | Pure chess rules + game-history management behind a facade over the approved rules library (ADR-0002). Landed in Phase 1 |
| `crates/chess-models` | Shared serializable domain/DTO types (pure data; **no `chess-core` dependency**); includes the `InvitationToken` newtype (multiplayer.md §9.6) |
| `crates/chess-protocol` | Generated Protobuf wire types (`ClientMessage`/`ServerMessage`, envelopes, errors); prost-only, no internal dependencies (ADR-0006 rev. 4) |
| `crates/game-server` | Authoritative sessions, command pipeline, repositories, **all core↔protocol↔models conversions**, **optional** AI-opponent module (ADR-0008) |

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
        GS[Game-server sessions + command pipeline]
        EN[AI-opponent module, optional]
        REPO[(PostgreSQL authoritative / file dev-test)]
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
ADR-0001. Horizontal scaling is **documented as future seams, not built**
(multiplayer.md §11.2).

---

## 3. Crate dependency graph (target)

```mermaid
graph BT
    CH[crates/chess-core pure rules facade]
    CM[crates/chess-models DTOs — pure data]
    CP[crates/chess-protocol generated protobuf types]
    GS[crates/game-server sessions + command pipeline + repos + optional AI module]
    API[packages/api server fns + shared client API]
    UI[packages/ui shared Dioxus components]
    WEB[packages/web]
    DESK[packages/desktop]
    MOB[packages/mobile]

    GS --> CH
    GS --> CM
    GS --> CP
    API --> CH
    API --> CM
    API --> CP
    API -. server feature .-> GS
    UI --> CH
    UI --> CM
    UI --> CP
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
> builds never see `game-server`. There is **no** `chess-models →
> chess-core` edge (reversed in ADR-0003 rev. 2); all core↔models↔protocol
> conversions live in `game-server`.

### Dependency direction rules

1. **`chess-core`** depends only on the approved rules library (ADR-0002 —
   `cozy-chess 0.3.4`, MIT, behind a facade) plus optional `serde`. No
   Dioxus, no axum, no persistence, no WebSocket transport, no async
   runtime, **no AI engine**. Usable on every target incl.
   `wasm32-unknown-unknown` **(V — built and tested in Phase 0/1)**.
2. **`chess-models`** depends on `serde` only — **no `chess-core`
   dependency**: pure-data DTOs shared by both sides. Prevents `chess-core`
   becoming an infrastructure dump, prevents an `api` ↔ `game-server`
   cycle, and keeps DTO consumers free of the rules facade.
3. **`chess-protocol`** depends on `prost` only — **no internal
   dependencies**. Generated from `.proto` sources via `prost-build`
   (`multiplayer.md` §4.6); importable by any client crate without server
   deps.
4. **`game-server`** depends on `chess-core` + `chess-models` +
   `chess-protocol` + tokio/axum/sqlx and the storage adapters.
   **Server-only.** Contains the optional `ai-opponent` module; the engine
   is invoked through a project-owned `Engine` abstraction (§7), never
   linked into or required by `chess-core`. **All conversions** between
   core types, protocol messages, and models DTOs live here.
5. **`packages/api`** depends on `chess-core` + `chess-models` +
   `chess-protocol` always; on `game-server` only under its `server`
   feature (pattern documented in `packages/api/README.md`).
6. **`packages/ui`** depends on `chess-core`, `chess-models`,
   `chess-protocol`, `api`. Never `game-server`, never platform crates,
   never `web_sys`.
7. **Platform crates** compose `ui` + `api` + platform-specific deps.
8. No cycles. Checked per-feature in CI.

### Facade rule (chess-core)

`chess-core`'s **public API exposes only project-owned types**
(`Position`, `Square`, `Piece`, `Color`, `Move`, `San`, `GameResult`,
`GameStatus`, errors). Third-party rules-library types stay in private
modules; conversion happens at the boundary. The facade test suite doubles
as a conformance suite, making a backend swap a contained change. Full
option analysis: ADR-0002.

### Why `chess-models` and `chess-protocol` exist

- `chess-core` must stay rules-only (root + crate AGENTS.md).
- Wire types must be usable by `game-server` without Dioxus, and
  `game-server` must not depend on `api` (inversion; `api` server functions
  call `game-server` ⇒ cycle).
- Generated Protobuf types get their own crate (`chess-protocol`, prost-only)
  so browser clients can import wire types without any server dependency;
  `chess-models` stays pure data with **no `chess-core` dependency**.
- `chess-models` was already recommended in the project README — not new.

---

## 4. Domain model

Core concepts (wire shapes live in `chess-protocol`; DTOs in
`chess-models`; authoritative contract: multiplayer.md rev. 11 §5–§7):

| Concept | Description |
|---|---|
| `GameId`, `PlayerId`, `ConnectionId` | Newtype identifiers (UUID games; `PlayerId` is the stable verified identity — the only identity referenced by seats, subscriptions, and command authorization, ADR-0009) |
| `InvitationToken` | High-entropy (≥128-bit CSPRNG; 32 random bytes / 256 bits, multiplayer.md §9.6), single-use join secret (owner-approved decision #5): issued on `CreateGame`, consumed on `JoinGame` (**bearer** — possession authorizes an otherwise eligible unseated presenter; game + seat bound), stored hash-only (SHA-256, domain-separated) with a recovery-only encrypted column for `CreateGame` ack replay (multiplayer.md §8.8, Stage 2.7), never logged; distinct from the WS transport ticket; `game_id` is the lookup identifier, not the join secret |
| `Position` | Facade type: board + side-to-move + castling rights + ep square + halfmove/fullmove counters |
| `GameHistory` | **Position history** managed with the game: Zobrist hash per ply over the normalized `RepetitionKey` (placement + side to move + castling availability + en-passant availability only where a legal en-passant capture exists — multiplayer.md §5.6), halfmove clock, move list. *A current board position alone is NOT sufficient* — repetition rules require prior-position hashes |
| `Move` | Facade move; wire form UCI (+promotion); SAN derived (display only — the durable authoritative move record is UCI, multiplayer.md §7.5) |
| `version` | **One monotonic per-game `u64`**, starting at 0, +1 per accepted mutating command. The resync anchor, ack watermark, and optimistic-concurrency token (multiplayer.md §6.1; replaces the former three-version scheme) |
| `LifecycleState` | `WaitingForPlayers` / `Ready` / `Active` / `Finished` / `Archived` — exactly five states; cancellation maps to `Finished` with `result = cancelled` (no separate state). `Archived` is a **post-finish** transition that **retains** the result recorded at `Finished` (multiplayer.md §14C **OD-12**) |
| `GameResult` | `white_win` / `black_win` / `draw` / `cancelled` (enum unchanged); invariant `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL` (DB `CHECK`, multiplayer.md §7.4; **OD-12**, multiplayer.md §14C) |
| `PlayerSeat` | White / Black only, bound to an authenticated `PlayerId`. **No spectators** in the initial release (multiplayer.md §13). Multiple devices per player share one logical subscription `(game_id, player_id)` (§6.4) |
| `GameRecord` | Persisted game: lifecycle state, `initial_fen`, `current_version`, result, seats, ordered UCI moves, command records (multiplayer.md §7.3) |

Clocks, the FIDE §9.5.3 incorrect-claim penalty ledger, and timeout forfeits
are **excluded** from the initial release (multiplayer.md §5.7, §13): there
is no clock to run out, so disconnect never forfeits.

### Draw rules — claimable vs automatic

The rules library provides *components* (hashing, move generation, status
helpers); **history management and rule policy are application-owned**:

| Rule | Kind | Behavior |
|---|---|---|
| Threefold repetition | **Claimable** | Ends the game **only on a granted claim** (standard FIDE — it is not automatic). `ClaimDraw { rule }` is evaluated by chess-core **against the current position** (§5.6); snapshot flags mark claims *available* and never terminate the game. A **granted** claim ends the game immediately — the intended move is not played; an **inadmissible** claim causes no state change and no version bump, answered by `CommandAck::DrawClaimResult { granted: false, reason }` (a processed command with a negative evaluation — §5.6). The rev. 2 intended-move claim mode and the FIDE §9.5.3 +2 min incorrect-claim penalty are **dropped with clocks** (§5.6, §5.7) |
| Fifty-move rule | **Claimable** | Halfmove clock ≥ 100 (50 moves without pawn move/capture) ⇒ claimable (FIDE §9.2) — same claim flow and granted/inadmissible semantics as threefold (§5.6) |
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
threefold/fifty-move are evaluated **on demand** (multiplayer.md §5.6;
FIDE Articles 9.2, 9.3, 9.5) against the **current position** via
`ClaimDraw`: a **granted** claim draws the game (version +1); an
**inadmissible** claim is answered `CommandAck::DrawClaimResult { granted:
false, reason }` with no state change and no version bump. The rev. 2
intended-move mode and the +2 min penalty (§9.5.3) are dropped with clocks
(§5.6). cozy-chess's `Game Status`
enum records a v0.3.3 fix for exactly this precedence (V — CHANGELOG), but
we verify through the facade, not trust the enum.

### Authoritative state machine (server)

```mermaid
stateDiagram-v2
    [*] --> WaitingForPlayers: CreateGame
    WaitingForPlayers --> Ready: second seat filled
    WaitingForPlayers --> Finished: Cancelled (creator cancels)
    Ready --> Active: StartGame
    Ready --> Finished: Cancelled (either player cancels)
    Active --> Active: accepted move / offers / claims (non-terminal)
    Active --> Finished: checkmate / stalemate / automatic draw / granted claim / agreed draw / resignation
    Finished --> Archived: archival (operational; deferred)
    Archived --> [*]
```

Exactly five states (multiplayer.md §5.1); cancellation maps to `Finished`
with `result = cancelled` — there is no `Aborted` state, no clocks, and
disconnect never forfeits (§5.2, §5.7).

Clients send **intents**. Server validates membership → lifecycle → turn →
expected version → legality (`chess-core`) → persists in one transaction
(§8.2) → commits → publishes to subscribers (§6.4) (multiplayer.md §5, §8).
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
      repos:     Repositories::from_config()?, // PG (prod) or file (dev/test)
      auth:      SessionVerifier::new_in_memory(), // §9.1 abstraction; real provider deferred (ADR-0009, P5)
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
  stores the pre-move snapshot; server rejection (error ack) or a **version
  gap** (server `version` ahead of the client watermark) rolls back and
  resyncs via `RequestSync` (multiplayer.md §6.2). UI state is separate from
  authoritative state.
- **Renderer seam:** `BoardRenderer` (ADR-0004). MVP ships the 2D DOM
  renderer (CSS grid + pointer events, no HTML5 drag-and-drop); the 3D Bevy
  renderer implements the same seam later and the 2D stays permanently.
- **Client connection:** one `GameConnection` state machine per platform
  (`Connecting → Ready → Syncing → Live`, multiplayer.md §6.6), driven by
  signals; platform code supplies only the transport (WSS URL, ticket fetch).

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

### 8.1 Persistence (detail: ADR-0005 rev. 5, multiplayer.md §7)

| Data | Durability | Provider |
|---|---|---|
| Games, seats, moves, commands (`games`, `game_players`, `game_moves`, `game_commands` — §7.3) | Durable | **PostgreSQL** — authoritative from the first production deployment (§7.1, §11.1); file adapter **dev/test only** (§7.7) |
| Notification intent (`notification_outbox` — §7.3/§7.3d) | Durable | PostgreSQL — **transactional outbox** written inside the owning transition transaction (§14A **D-12**); the process-local registry lock is not the safety mechanism |
| Users, sessions | Durable | PostgreSQL with the real provider (P5); in-memory dev verifier until then (ADR-0009) |

There is **no `game_events` table** (§6.5): game state is fully derivable
from `initial_fen` + ordered UCI moves + command records, and audit/event
replay is deferred. There is **no Redis** (§11.2, §13) — ephemeral
presence/matchmaking scale-out is a documented future seam, not built.

Repository traits in `game-server` (`GameRepository` §7.2;
`UserRepository`/`SessionRepository` arrive with P5); adapters chosen by
validated config. PostgreSQL: SQLx migrations are the single source of
truth; §7.4 constraints (unique seats per game, unique
`(game_id, player_id, command_id)`, ply constraint, `lifecycle_state IN
(Finished, Archived) ⇔ result IS NOT NULL` — **OD-12**, multiplayer.md §14C);
`commit_transition` implements the §8.2 transaction sequence
**at READ COMMITTED isolation** (idempotency lookup → row lock →
**post-lock idempotency re-lookup** →
membership/lifecycle/legality/expected-version checks → candidate transition
→ CAS + atomic multi-table insert → commit → publish).
File adapter (dev/test only): **whole-document atomic replacement**;
corruption detected on load ⇒ **quarantine with the file preserved
byte-for-byte** (§7.7). Retention: finished games are retained
indefinitely — **no automatic archival or deletion**; manual archival only
later if operational evidence justifies it (owner-approved decision #3,
2026-12-14, §7.8/§14). Archival **retains** the result recorded at `Finished`
and never creates, clears, or changes a result (**OD-12**, multiplayer.md
§14C, owner-approved 2026-12-20); no `Finished → Archived` transition is
implemented.

**Durability guarantee (stated exactly):** a command is acknowledged
(`CommandAck`) only **after its transaction commits** (§8.2 step 12), and
state is published to subscribers only after that same commit (step 13) —
ack ⇒ durable, and broadcast never precedes persistence. Nothing stronger
is claimed: no group commit. All-or-nothing visibility comes from the single
transaction (PG) / whole-document replacement (file), not fsync alone, and
a crash between commit and publish is recovered by clients via snapshot
resync from the watermark (§6.2); duplicate `command_id` replays return the
stored ack without re-applying (§8.4).

### 8.2 Authentication (detail: ADR-0009 rev. 2, ADR-0006 rev. 4, multiplayer.md §9)

- **Abstraction first:** `SessionVerifier`/`AuthProvider` (§9.1) — WS
  upgrade and server functions depend only on the abstraction. The
  **in-memory implementation is behind a dev/test feature** (§9.3); the
  **real provider is deferred to P5** (owner-approved decision #1,
  2026-12-14, §9.5/§14 — provider selection remains open until P5; P3 is
  built and tested against the in-memory verifier only).
- **Game join authorization** is separate from session auth: joining a
  game requires a valid single-use **invitation token** (§9.6,
  owner-approved decision #5) — `game_id` alone is not a join secret;
  invalid/reused tokens are rejected `NOT_AUTHORIZED` (`invalid_invitation`).
- Future real provider: opaque session tokens in `HttpOnly`/`Secure`/
  `SameSite=Lax` cookies with server-side session rows; Argon2id
  credentials if password-based (proposal, not a decision).
- Web: cookies ride along on server functions and the WS upgrade;
  verification happens **at upgrade time** (§9.2).
- Desktop/mobile WebViews: **single-use WS ticket** (`?ticket=`) fetched via
  an authenticated server function, presented once during the upgrade,
  consumed atomically (TTL ~30 s, one-shot); identity bound server-side;
  tickets redacted from logs (§9.2.2).
- Client-supplied identity in messages is never trusted; commands are
  authorized against the verified `PlayerId` (ADR-0009).

### 8.3 Observability

`tracing` + spans per connection/command (`game_id`, `player_id`,
`command_id`, `version`); `ServerFnError` for API errors; typed
`GameCommandError` mapped to protocol errors (§10); startup-validated
config (fail fast); `GET /healthz`.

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
| [0003](decisions/0003-crate-layout.md) | Add `chess-core`, `chess-models`, `chess-protocol`, `game-server` (rev. 3) | **Approved — 2026-12-14** (rev. 3; P3-M1 gate satisfied). Partially implemented — `chess-core` landed in Phase 1; rest pending (P3-M1) |
| [0004](decisions/0004-rendering-strategy.md) | 2D DOM first; Bevy 3D gated behind renderer seam (P8) | Proposed |
| [0005](decisions/0005-persistence.md) | PostgreSQL authoritative; file adapter dev/test only; no Redis (rev. 5) | **Approved** — rev. 3 2026-12-15 (round 45); rev. 4 2026-12-16 (round 49); rev. 5 2026-12-19 (round 55) |
| [0006](decisions/0006-protocol-and-auth.md) | Protobuf WebSocket protocol (`chess.v1.protobuf`); upgrade-time auth (cookie/ticket); invitation-token join secret (rev. 4) | **Approved — 2026-12-14** (rev. 4; P3-M1 gate satisfied) |
| [0007](decisions/0007-dioxus-version.md) | Dioxus version strategy (0.7.1 vs 0.7.10) | **Approved — 2026-12-12** |
| [0008](decisions/0008-ai-opponent-engine.md) | AI opponent engine: Arasan 26.1 as server-side UCI process | **Proposed — requires explicit owner approval (license + engine)** |
| [0009](decisions/0009-auth-abstraction.md) | `SessionVerifier`/`AuthProvider` abstraction; in-memory dev/test impl; real provider deferred (rev. 2) | **Approved — 2026-12-15** (rev. 2; ref `0a3ddab`) |

**Approval status (2026-12-14, updated 2026-12-19):** the seven Phase 2 owner decisions
(1–7) in [multiplayer.md](multiplayer.md) §14 were **approved
2026-12-14** (round 19) and are recorded across the documents.
Separately, **ADR-0003 rev. 3 and ADR-0006 rev. 4 were explicitly
approved 2026-12-14** (round 21), satisfying the P3-M1
architecture-decision gate; **ADR-0009 rev. 2 was approved 2026-12-15**
(round 29, ref `0a3ddab`), closing the P3-M2 gate; and **ADR-0005 rev. 3
(2026-12-15, round 45), rev. 4 (2026-12-16, round 49), and **rev. 5
(2026-12-19, round 55)** were approved**,
satisfying the P3-M3 design-approval gate — implementation still requires
separate owner authorization per milestone. **All other ADRs remain
Proposed** (0001, 0004, 0008) and still require explicit owner approval
before their milestones start. ADR-0008 (AI engine / license
question) must not be assumed approved. Provider *selection* remains an
open decision resolved in P5 (deferral approved, decision #1).
Separately, **Stage 2.5** (round 24) reconciled the contract documents to
`multiplayer.md` rev. 5 / `implementation-roadmap.md` rev. 5 and recorded
five **proposed** protocol additions and the bounded P3-M2 scope in
`multiplayer.md` §14A; **Stage 2.6** (round 25) updated the contract
documents to `multiplayer.md` rev. 6 / `implementation-roadmap.md` rev. 6
— unified ack contract (§4.4), `GameEvent` envelope identity (§4.2),
bearer invitation redemption + hashing contract (§9.6), first-frame
validation sequence (§4.5 rules 6–7) — with §14A D-2/D-4/D-5 updated in
place; **Stage 2.7** (round 26) updated them to
`multiplayer.md` rev. 7 / `implementation-roadmap.md` rev. 7 — the
CreateGame idempotency path (§8.8: `create_requests` + recovery-only
encrypted token column), the draw-decline transition (§5.5 rule 9),
terminal-move result delivery via the authoritative snapshot (§4.4), the
§9.6 bearer-wording reconciliation and domain-separation wording
correction — with §14A D-5 amended in place; **Stage 2.8** (round 27)
updated them to `multiplayer.md` rev. 8 / `implementation-roadmap.md`
rev. 8 — the §8.8 AES-256-GCM encryption envelope + key lifecycle and
the pinned `invitation_token_hash` representation; **Stage 2.9** (round
28) applied in-rev. 8 corrections — AAD creator-identity reconstruction
from `create_requests.player_id` (§8.8), encrypted-token/idempotency
retention coordination (§7.3/§7.8/§8.8), and stale-reference +
`BYTEA(32)` notation fixes — with none of §14A's entries owner-approved,
and §14A approval does not approve the documents, any ADR, or P3-M2.
**Round 49** (2026-12-16) subsequently reconciled the contract documents
to `multiplayer.md` rev. 10 / `implementation-roadmap.md` rev. 10 —
ADR-0005 rev. 4 §§11–12 (repository-generated `GameId` + recoverable
`CreatedGame` result; durable pending draw-offer state), §14A D-3/D-5/D-9
amended in place, D-11 added — and **round 50** reconciled stale live
 references and acceptance wording (M3.1b fake-repository evidence limits;
D-6…D-10 token-recovery scope; `created_at_version` wording). **Round 55**
(2026-12-19) finalized the P3-M3.2 persistence/outbox contract — ADR-0005
**rev. 5 §13** (transactional outbox notification intent, OD-1 **Option A**)
and `multiplayer.md` **rev. 11** (§7.3 DDL, §7.3d, §14A **D-12**, §14B
**AM-1…AM-4**: strict terminal-event-before-snapshot ordering, monotonic
snapshot versions, withdrawal of the version-zero broadcast proposal, and
per-physical-connection initialization) — with the finalized implementation
plan in [`plans/p3-m3.2-postgres-outbox.md`](plans/p3-m3.2-postgres-outbox.md).
**Round 55 is documentation and plan finalization only: P3-M3.2
implementation remains unauthorized** pending the owner's review and approval
of the finalized contract and plan. See
[review-notes.md](review-notes.md) (rounds 12–13, 19, 21, 24–28, 45,
49–50, 55).