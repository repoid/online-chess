# Online Chess — Architecture Overview

> Status: **Proposed — rev. 2** (post architecture review; awaiting approval)
> Date: 2026-12-08 · Rust toolchain: 1.100.1 · Dioxus: 0.7.1 (pinned)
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

No build of this repository has been performed yet (no `Cargo.lock` exists);
nothing below claims otherwise.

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
- `dioxus` is `0.7.1` in `[workspace.dependencies]`; latest stable `0.7.10`
  **(V — crates.io, 2026-07-30)**. See ADR-0007.

### Server-dependency responsibilities (reconciled)

- **`packages/api`** owns the **server-function layer**: `#[post]`/`#[get]`
  definitions and client stubs. Under its `server` feature, function bodies
  call into `game-server`. It does *not* own the listener, router, or WS route.
- **`packages/web`** owns the **server composition root** under its `server`
  feature: config loading, the custom `axum::Router`, the Dioxus mount, the
  WS route, shared `AppState` construction (§4), and `main()`. It depends on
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

1. **Dioxus fullstack** — SSR, hydration, server functions (§4 documents the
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
    GS -. server feature .-> API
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