# Review Notes — Architecture Review Round 2

> Date: 2026-12-08 · Scope: the corrections applied after the project-owner
> architecture review, the open uncertainties, the approval table, and the
> evidence ledger. Read together with the decision index in `overview.md` §10.

Verification key used throughout the docs: **(V)** = verified against
crates.io API, docs.rs, official sites, or actual crate **source code**
(downloaded tarball); **(S)** = plausible but unverified — a spike or phase
gate proves it. No `cargo build` had been run in this repository at review
time (no `Cargo.lock` existed), so *nothing* is claimed as build-verified.

---

## 1. Corrections applied in this review

### 1.1 Chess correctness

- **Perft values fixed** (roadmap P1, ADR-0002): startpos
  d1–d5 = 20 / 400 / 8,902 / 197,281 / 4,865,609. Explicit Kiwipete values
  added: FEN `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq
  - 0 1`, d1–d4 = 48 / 2,039 / 97,862 / 4,085,603, d5 = 193,690,690 (optional
  nightly). Source cited: chessprogramming.org "Perft" (CC BY-SA 3.0).
- **Draw rules split** into claimable (threefold, fifty-move) vs automatic
  (fivefold, 75-move, dead position) in overview.md §4 and roadmap P1;
  checkmate precedence over the 75-move rule is an explicit P1 test
  ("75th move delivers mate ⇒ mate wins").
- **Position history** is now a first-class model: `GameHistory` (Zobrist
  hashes per ply, halfmove/fullmove counters, repetition index) in
  `chess-core` — repetition detection no longer depends on a bare board
  position, and library game-status APIs are not trusted alone.

### 1.2 Chess rules library (was ADR-0002 "chess engine")

- The old ADR-0002 conflated the rules library with the AI engine and
  assumed owner approval of GPL. It was rewritten as
  **`0002-chess-rules-library.md`** and the AI engine moved to a new
  **`0008-ai-opponent-engine.md`**.
- Proposal changed from **shakmaty 0.30.3 (GPL-3.0-or-later)** to
  **cozy-chess 0.3.4 (MIT)** behind the same facade, with shakmaty retained
  only as an owner-approval fallback. `chess`/`legal_chess`/`pleco` evaluated
  and rejected (stale since 2019–2021).
- The facade rule is now explicit (overview.md §3): `chess-core` public API
  exposes **only project-owned types**; a public-API boundary test is P1
  acceptance.

### 1.3 AI engine (new component)

- Engine abstraction defined (overview.md §7, ADR-0008): project-owned
  `Engine` / `EngineRequest` / `EngineResponse` / `EngineConfig` /
  `EngineDifficulty`; UCI child process behind it; **AI suggestions always
  validated against server-side legal moves** — never authoritative.
- Execution modes evaluated: server-side process (recommended MVP), desktop
  local process (deferred), WASM (**not assumed feasible** — no emscripten
  build exists; native binaries do not run in browsers), remote engine
  service (later redeployment of mode 1).
- Server-only rationale documented, including the licensing correction:
  **server-only execution does not remove distribution obligations** when
  the binary ships in our product/deployment (server images).

### 1.4 Shared server state

- overview.md §5 now specifies the exact mechanism, sourced from the
  dioxus-server **0.7.1 crate source** (not docs — the docs.rs build for
  0.7.x failed): `ServeConfig::context_providers(...)` (inserted for both
  the SSR root and server functions per `src/server.rs` / `src/config.rs`)
  plus our own axum routes using `State<Arc<AppState>>` on the same router,
  with Dioxus mounted as fallback via `serve_dioxus_application`. One
  `GameRegistry` instance is shared by both paths. Spike **S-S1** remains
  the implementation gate (docs-level evidence is strong but no build ran).

### 1.5 WebSocket auth & protocol

- **Ticket contradiction resolved** (ADR-0006 D-2, multiplayer.md §4.1):
  authentication happens **once, at HTTP upgrade** — session cookie (web) or
  single-use ticket (`?ticket=`, TTL ~30 s, ≥128-bit random, consumed via
  `remove_if_valid()` — atomic lookup+removal). `hello` carries **no
  identity**, only `{ game_id?, last_seq }`. Ticket redacted in access/span
  logs; residual risk documented.
- Sequence semantics pinned (multiplayer.md §5): per-game monotonic server
  `seq` from 1; client `cmd_id` UUID as idempotency key + ack correlation;
  exactly one ack per command; stale command ⇒ `error(stale)` + client
  rollback/resync; duplicates replay from a 256-entry cache with honest
  eviction semantics (§5.5); snapshot-vs-delta rule in §5.3.

### 1.6 Persistence & recovery

- Durability wording made exact (ADR-0005, multiplayer.md §7): event log is
  append-only per game; **fsync policy and broadcast ordering** stated so no
  stronger guarantee is claimed than write-through-with-recovery-replay;
  crash windows (persist vs broadcast) analyzed; clients recover via `seq`
  resync; duplicate commands after cache eviction rejected by turn/stale
  checks; clocks recover using wall-clock deltas with monotonic-time
  caveats documented.

### 1.7 Version & dependency consistency

- **Dioxus 0.7.1 vs 0.7.10** (ADR-0007 rev. 2): semver ranges vs pins
  explained; `"0.7.1"` caret semantics already admit 0.7.10; recommendation
  is to let the Phase 0 resolve produce `Cargo.lock` (likely 0.7.10) and
  commit it — no arbitrary bump outside that flow.
- **tokio-tungstenite** (ADR-0006 D-1): `axum::extract::ws` (axum 0.8,
  `axum/ws`) provides the upgrade; **no direct runtime dependency** needed in
  `game-server`. 0.28 is dioxus-server's internal dep; 0.30.0 exists on
  crates.io. Only an E2E-test dev-dependency is contemplated.
- **Redis** role reconciled: ephemeral-only (presence, matchmaking, future
  cross-node relay) everywhere — no persistence role claimed.
- **`packages/api` vs `packages/web` server responsibilities** reconciled
  (overview.md §1 "Server-dependency responsibilities"): `api` carries
  shared server *functions* and protocol types; `web` is the server
  composition root (main, router, AppState); `ui` stays renderer/UI only.

### 1.8 Scaling assumptions

- multiplayer.md §9 now states honestly that horizontal scaling **will
  require changes**: game-to-node ownership, connection routing/redirects,
  ownership transfer after node failure, cross-node event delivery (Redis
  pub/sub or similar), shared durable storage. Existing decisions that help
  (registry keyed by game id, actor-per-game, `Engine` trait transport
  agnostic, event-sourced state) and the parts that must be replaced are
  itemized. MVP ships single-node; nothing distributed is claimed.

### 1.9 Document hygiene

- Duplicated paragraphs/risk sections removed; ADR titles/statuses aligned
  with the overview decision index (0001–0008, including the new 0008 row);
  roadmap acceptance criteria renumbered to the P0–P9 phase map; **browser
  E2E multiplayer testing moved into P4 (MVP gate)** with P7 only re-running
  it against bundles; roadmap now separates rules correctness / local play /
  multiplayer / auth / AI / 3D / platform hardening, and AI is explicitly
  *not* an MVP prerequisite (P6, optional).
- Stale cross-references fixed: overview "(P7)"→"(P8)" for 3D asset
  boundaries (×2), ADR-0004 "Phase 1–3"→"P2–P4"/"P8" (×5), roadmap
  "Phase 5-era"→"P7", platform-support iOS "Phase 5"→"P7", roadmap
  cross-phase-rules tail completed.

---

## 2. Unresolved technical uncertainties (open at review time)

| # | Uncertainty | Where it resolves | Fallback if it fails |
|---|---|---|---|
| U-1 | `ServeConfig::context_providers` end-to-end behavior (server function reads context seeded by an axum route on the same `Arc`) under `dx serve` proxying — source-verified but never built | **S-S1 spike, P0** | `dioxus-fullstack` internals or an axum-only composition with manually invoked server-function handlers (documented escape hatch) |
| U-2 | cozy-chess compiles for `wasm32-unknown-unknown` and passes perft d4 through the facade | **S-S2 spike, P0** (full suite P1) | Reopen ADR-0002: shakmaty (with owner GPL acceptance) or `chess` |
| U-3 | cozy-chess FEN/SAN/PGN serialization surface (exact API breadth not yet enumerated) | P1 scoping | Facade implements FEN/SAN/PGN over movegen + history (budgeted, non-blocking) |
| U-4 | cozy-chess maintenance: dormant since 2024-04-05 (~2.7 y). No upstream fixes if our suite finds a bug | P1 conformance run | Patch/fork, or reopen ADR-0002 per U-2 |
| U-5 | cozy-chess MSRV and dependency tree hygiene | P0/P1 (lockfile + `cargo tree` review) | Pin or patch |
| U-6 | Arasan binary behavior on our target host (UCI `go`/`setoption`/`ucinewgame`, resource profile, CCRL rating) | P6 gates | Different engine or remote engine service (trait is transport-agnostic) |
| U-7 | WebView cookie behavior per desktop/mobile platform (shared cookie store with fetch?) | P7 spike | WS ticket path (already the designed fallback, ADR-0006 D-2) |
| U-8 | Bevy 0.20 embedded in a Dioxus web component on wasm32 (pointer drag, frame budget) | P8 gate spike | 3D ships desktop-first (documented degradation) or 3D deferred |
| U-9 | `dx` CLI version behavior for fullstack proxying on this toolchain | P0 (recorded) | Manual axum serve in dev |
| U-10 | perft d5 Kiwipete (193,690,690 nodes) CI time budget | P1 CI setup | Nightly job; d4 in PR CI |

## 3. Decisions requiring project-owner approval

| ADR | Decision | Approval weight |
|---|---|---|
| **0002** | Chess rules library: **cozy-chess 0.3.4 (MIT)** behind facade | **Approved — 2026-12-12** (explicit owner approval recorded; dormancy risk and P1 reopen condition retained) |
| **0008** | AI opponent: **Arasan 26.1 (MIT)**, server-side UCI child process | **Explicit — license + engine.** Stockfish is stronger but GPL-3.0-or-later; server-only ≠ license-free (we distribute the server binary/image). Arasan's bundled nets/book/assets verified **individually** at P6. P6 binary-level verification |
| 0001 | Single axum server; Dioxus mounted via `DioxusRouterExt` fallback | Standard proposal (P0 gate) |
| 0003 | Crate layout: `chess-core`, `chess-models`, `game-server` | Standard proposal (P0 gate) |
| 0004 | 2D DOM renderer first; Bevy 3D gated behind seam | Standard proposal |
| 0005 | Repo traits; file MVP → PostgreSQL; Redis ephemeral-only | Standard proposal |
| 0006 | Versioned JSON protocol; upgrade-time auth; seq semantics | Standard proposal |
| 0007 | Dioxus version: resolve-and-lock at P0 (likely 0.7.10), no arbitrary bump | Standard proposal |

No approval below the "Explicit" row blocks *writing* code, but per the
cross-phase rules: **P0 requires 0001/0003/0007 + this table; P1 requires
0002 (now approved); P6 requires 0008.**

## 4. Claims that remain unverified in this repository

- **Nothing has been compiled.** No `Cargo.lock`, no CI, no build ever run
  here; all platform crates are the stock template. Every
  "template-verified" claim in platform-support.md is metadata-level only.
- Dioxus integration evidence is **source-read** (dioxus-server 0.7.1
  tarball) — not executed.
- cozy-chess / Arasan evidence is **metadata-level** (crates.io API, GitHub
  license pages, release assets) — no binary or perft run.
- Perft/Kiwipete reference values are cited from chessprogramming.org, not
  independently computed here.
- Bevy platform-target support is per official docs, not built.

## 5. Licensing references

**cozy-chess 0.3.4 — MIT**
- https://docs.rs/crate/cozy-chess/0.3.4 (crate page, license field)
- https://github.com/analog-hors/cozy-chess (repo; LICENSE file)
- Obligation if adopted: retain copyright + MIT notice in third-party
  notices. Dormancy note: repo last commit 2024-04-05.

**Arasan 26.1 — MIT**
- https://arasanchess.org/license.shtml (official license page)
- https://github.com/jdart1/arasan-chess/blob/master/LICENSE — covers
  `src`, `book`, `doc`, `prj`, `tests`, `network` dirs (1994–2026)
- Carve-outs observed: lunasvg (MIT), SVG piece art (MIT), chess-openings
  data (CC0). Nalimov egtb **not distributed in source repo**.
- Release assets (v26.1, 2026-10-12): Linux tar.gz, Intel/ARM dmg,
  Windows 32/64-bit exe (~29 MB).
- **Bundled assets:** neural nets (`network/`) and the opening book
  (`book/`) require **independent license verification at P6** — the
  LICENSE text claims MIT over those directories, but each asset is
  verified individually before vendoring (a permissive engine license does
  not automatically cover third-party assets bundled beside it).
- Obligation if adopted: retain copyright + license text alongside the
  vendored binary (server images and any desktop bundle).

**Perft reference values** — chessprogramming.org "Perft" (CC BY-SA 3.0):
startpos 20 / 400 / 8,902 / 197,281 / 4,865,609; Kiwipete
`r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`
→ 48 / 2,039 / 97,862 / 4,085,603 / 193,690,690.

## 6. Required technical spikes (before or at Phase 0)

| Spike | Phase | Proves | Failure path |
|---|---|---|---|
| **S-S1** shared server state | P0 (gate) | Server function reads `consume_context` data seeded by an axum route/WS handler on the same `Arc<AppState>` via `DioxusRouterExt` under `dx serve` | U-1 fallbacks; ADR-0001 composition section updated |
| **S-S2** cozy-chess wasm32 + perft | P0 (gate) | cozy-chess 0.3.4 compiles for `wasm32-unknown-unknown` in a scratch crate; startpos perft d4 through the facade matches 197,281 | Reopen ADR-0002 (shakmaty/GPL or `chess`); owner re-approves |
| (P7) WebView cookie behavior | P7 | Whether desktop/mobile WebViews share cookies with `fetch`/WS upgrade | Ticket path (already designed) |
| (P8) Bevy-in-Dioxus embed | P8 gate | Bevy 0.20 in a Dioxus web component on wasm32, pointer drag, frame budget | 3D desktop-first or deferred |

Later gates (P1 conformance, P4 E2E, P6 Arasan binary) are phase acceptance
criteria, not pre-Phase-0 spikes.

---

## 7. Final correction round (round 3 — independent review)

Six issues from the independent review, all resolved in-place (documentation
only; no manifests or source touched):

1. **Workspace membership (roadmap P0, ADR-0003):** P0 no longer proposes
   `members = ["packages/*", "crates/*"]` — `crates/chess-core` has no
   manifest, and the glob would match a manifest-less directory. **Chosen:
   explicit member list** (the five existing packages at P0); each new crate
   is appended as a one-line explicit entry together with its manifest.
   Cargo's glob behaviour for manifest-less directories is deliberately not
   relied upon.
2. **Dependency graph (overview §3):** the dotted edge was inverted
   (`GS -. server feature .-> API`); corrected to
   `API -. server feature .-> GS` — `packages/api` depends on `game-server`
   under its `server` feature, not the reverse. An explicit arrow convention
   note now accompanies the graph (source → dependency).
3. **WebSocket command sequencing (multiplayer.md §5, ADR-0006 D-3):** the
   `cmd` schema now carries `expected_pos` (the field the pipeline's stale
   check referenced as `client_seq` but never defined). Two distinct
   versions are defined: per-game **event `seq`** (all events; resync
   anchor/watermark) vs per-game **`pos_version`** (only position/game-
   status-changing events — `start`, `move`, `resign`, `draw_result`,
   `timeout`). A clock tick or presence event advancing `seq` can no longer
   make a pending move stale. Acks carry `applied_seq` + `applied_pos`;
   optimistic-move, stale, and reconnect interplay spelled out in §5.3–5.5.
4. **Persistence concurrency (ADR-0005 §2 ↔ multiplayer.md §7.3):** the
   "single global tokio mutex around all file IO" wording (which
   contradicted the per-game writer mutex) is superseded by a **two-class
   model**: per-game writer mutex for `events.jsonl` appends (independent
   games persist concurrently; ordering via the session task) vs atomic
   temp+fsync+rename replacement for record/snapshot/metadata files (no
   lock needed). The fsync-before-ack durability guarantee is unchanged.
5. **Draw rules (overview §4, roadmap P1, multiplayer §10):** threefold/
   fifty-move **claims are evaluated on the intended move** (turn-checked,
   replayed into a copy of `GameHistory`, not applied until granted);
   dead positions (FIDE 5.2.2 automatic) are distinguished from broader
   insufficient-material heuristics (K+N+N v K not auto-drawn — backlog);
   explicit P1 acceptance tests added for both claim paths and the KNN case.
6. **Licensing precision (ADR-0002, ADR-0008, review-notes §3/§5):**
   categorical "GPL propagates to the whole application" wording replaced by
   the distribution-triggered combined-work reading, with an explicit note
   that GPL-3 has **no network clause** (server-side use is not AGPL-style
   disclosure; AGPL §13 would apply only to AGPL code). Both ADR-0002 and
   ADR-0008 remain **Proposed — pending explicit owner approval**. New
   requirement recorded: Arasan's bundled networks, opening book, and other
   assets are **verified individually at P6** before vendoring.

**Files changed in round 3:** `overview.md`, `multiplayer.md`,
`implementation-roadmap.md`, `decisions/0002-chess-rules-library.md`,
`decisions/0003-crate-layout.md`, `decisions/0005-persistence.md`,
`decisions/0006-protocol-and-auth.md`, `decisions/0008-ai-opponent-engine.md`,
`review-notes.md`. (No change to `platform-support.md`, ADR-0001, ADR-0004,
ADR-0007, `Cargo.toml`, `Cargo.lock`, or any source.)

---

## 8. Chess-rules & persistence consistency round (round 4)

Three remaining issues from the independent review, resolved in-place
(documentation only; no manifests or source touched):

1. **Claimable draws corrected — claim-only.** Overview §4 had classified
   threefold/fifty-move as claimable while *also* auto-applying them after
   every move; standard FIDE ends the game for neither without a claim.
   Corrections: automatic application removed (fivefold, 75-move, and
   dead-position termination remain automatic); claims supported in two
   modes — **current position** and **intended legal move** producing the
   repetition/halfmove threshold. Protocol: `draw_claim` kind extended to
   `draw_claim{rule: threefold|fifty_move, move?: {from,to,promotion?}}`
   (the old `draw_claim{rule}` shape could not communicate the intended
   move). New **multiplayer.md §5.7** specifies turn ownership (player to
   move, FIDE 9.3.b), validation via copy-of-history simulation with zero
   mutation until grant, grant events (`move` + terminal `draw_claimed`),
   rejection acks (no event, no log, no broadcast — recorded MVP
   simplification), and interaction with `expected_pos`/precedence. Round-3
   item 5's auto-apply wording is **superseded** by this item. Nine P1
   acceptance tests added (current-position ×2, intended-move ×2, illegal
   intended move, wrong player, failed-claim invariance, automatic
   fivefold/75-move, mate-over-75-move precedence).
2. **Rename durability (ADR-0005 §2, multiplayer.md §7.3).** The POSIX
   procedure is now spelled out: temp write → `fsync`(file) → `rename` →
   **`fsync`(parent directory)** when the rename itself must survive power
   loss. Three guarantees explicitly distinguished: atomic *visibility* of
   a rename (POSIX and Windows alike), *content* durability (`fsync` /
   `FlushFileBuffers`), and *directory-entry* durability (POSIX step 4; on
   Windows delegated to NTFS journaling — no separate directory fsync, not
   claimed to equal the POSIX procedure). Overview §8 persistence summary
   cross-references ADR-0005 §2.
3. **Dead-position wording (overview §4).** The four FIDE 5.2.2 material
   configurations are now stated as the **recognized dead-position cases
   covered by the MVP**, not an exhaustive material-only implementation of
   Article 5.2.2 (the article's general principle is undecidable in general
   and not claimed). True dead position (no legal sequence can mate) vs
   material heuristics that prove nothing (K+N+N v K) remains explicitly
   distinguished.

**Files changed in round 4:** `overview.md`, `multiplayer.md`,
`implementation-roadmap.md`, `decisions/0005-persistence.md`,
`review-notes.md`. (ADR-0006, ADR-0002, and `platform-support.md` already
consistent — the two-version D-3 note and the licensing wording were
round-3 work and needed no change.)

---

## 9. FIDE draw-claim semantics round (round 5)

Round 4's intended-move claim spec was wrong in two places, corrected per
FIDE Laws of Chess **Articles 9.2, 9.3, 9.5** (§9.5.1 current position,
§9.5.2 intended move, §9.5.3 incorrect-claim penalty; server acts as
arbiter):

1. **Successful intended-move claim (was: "the intended move is played as
   part of granting").** Per §9.5.2 a correct intended-move claim ends the
   game **immediately and the intended move is NOT played**: board
   placement, side to move, castling rights, en-passant square, halfmove
   counter, and `GameHistory` are preserved exactly as before the claim;
   the intended move is claim metadata only. The `move` → `draw_claimed`
   event sequence is replaced by a **single terminal `draw_claimed` event
   (no `move` event)**; `pos_version` increments once via that terminal
   event, not as though a move were applied.
2. **Incorrect intended-move claims (was: "no event, no log, no broadcast"
   for all rejections).** Per §9.5.3 the rejections split into four
   **outcomes A–D** (multiplayer.md §5.7 outcome table): **A** granted;
   **B** illegal/malformed intended move or wrong player — ack only, no
   state change (documented as our explicit rule: §9.5.3 governs *legal*
   intended moves, so 9.5.3 compliance is not overstated); **C** failed
   current-position claim — game continues without a move, `draw_claim_failed`
   record event, opponent +2 min; **D** failed intended-move claim with a
   legal move — **the move is played** (`move` event, `pos_version` +1)
   plus the record event, opponent +2 min. The +2 min penalty is applied
   within the same persist step (one fsync, one ack); if a claim path ever
   ships before clocks are enabled, the penalty is recorded as event
   metadata (`penalty_secs: 120`) and applied when clocks are live — an
   explicit deferral, not silent FIDE non-compliance.
3. **Sequencing/consistency:** separate event flows defined per outcome;
   `seq`, `pos_version` (record events never increment; only applied moves
   and status-changing terminal events do), acks, broadcast, and reconnect
   replay verified consistent (a reconnecting client after outcome D
   replays move + record events identically).

**Tests:** roadmap **P1** (engine-level detection: both modes, board
invariance on evaluation, illegal-move/wrong-player detection, automatic
fivefold/75-move, mate precedence) and **P3** (protocol-level outcome
flows A–D, no-move-event-on-grant, +2 min penalties, pos_version-only-on-
applied-move, reconnect reproduction) — together covering all ten
round-5 acceptance cases. multiplayer.md §10 rows updated (chess-core
detection; game-server outcome matrix; integration reconnect replay).

**Files changed in round 5:** `overview.md` (§4 table rows + precedence
paragraph), `multiplayer.md` (§5.7 rewrite, §5.4 pipeline line, §8 error
table, §10 rows), `implementation-roadmap.md` (P1 detection tests, P3
outcome-flow acceptance), `review-notes.md`. (No ADR changes needed —
ADR-0005/0006 do not specify claim behavior; the protocol decision ADR-0006
remains consistent.)

**Consistency fixes found during the round-5 sweep:** the §8 error table
still carried `Stale { server_seq }` — a round-3 residue (the stale check
has compared `pos_version` since round 3) — corrected to
`Stale { pos_version }`, and the four draw-claim error codes
(`not_to_move`, `illegal_intended_move`, `no_repetition`,
`halfmove_below_threshold`) added with their outcome-B vs outcomes-C/D
ack semantics; the §5.4 pipeline line "untouched unless granted" corrected
(outcome D applies the move even on failure).

---

## 10. Final draw-claim protocol consistency round (round 6)

Four remaining details from round 5, resolved in-place (documentation
only; no source, manifests, dependencies, or configuration touched; no
implementation phase begun). The round-4 error remains fixed throughout:
a **successful** intended-move claim never applies the intended move.
Round-5 wording superseded by this round: "`pos_version` increments once
via the terminal `draw_claimed` event" and "recorded as event metadata
(`penalty_secs: 120`) and applied when clocks are live" (both replaced
below); historical rounds 3–5 above are left as the record of their time
and are superseded where they conflict.

1. **`pos_version` semantics (multiplayer.md §5.2, §5.7; ADR-0006 D-3).**
   Three versions now defined: **`server_seq`** — per-game total order of
   persisted events, +1 per event, gapless, resync anchor (wire names
   `seq`/`last_seq`/`as_of_server_seq`/`applied_server_seq` all carry it);
   **`pos_version`** — chess-position version only, +1 iff a move is applied
   (invariant: equals applied-move count; creation/`start` = 0; terminal
   status, record, penalty, clock, presence events never increment it);
   **`game_version`** (new) — non-position game-state version, +1 per
   status transition (`start`, terminal events, a game-ending move) and
   per penalty-ledger change (`draw_claim_failed`, `clock_penalty_applied`).
   Outcome effects (§5.7 table): **A** granted (either mode) —
   `draw_claimed` only, no position change, `pos_version` unchanged,
   `game_version` +1, `server_seq` +1; **B** inadmissible — no events, all
   versions unchanged; **C** failed current-position — `draw_claim_failed`
   only, `pos_version` unchanged, `game_version` +1, `server_seq` +1;
   **D** failed intended-move (legal) — `move` + `draw_claim_failed`,
   one move applied, `pos_version` +1 exactly once, `game_version` +1,
   `server_seq` +2. Stale checks compare `expected_pos` to `pos_version`
   only (never `server_seq`/`game_version`); acks carry post-operation
   `applied_server_seq`/`applied_pos_version`/`applied_game_version`
   (none for B); snapshots carry all three versions with
   `as_of_server_seq` on an envelope boundary; reconnect rules updated
   accordingly (§5.3–§5.5, §7.4, §8 note).
2. **Clock-penalty deferral (multiplayer.md §5.7 "Time penalty", §6).**
   `penalty_secs: 120` alone is explicitly insufficient. Each
   `draw_claim_failed` persists a full instruction (`penalty_id` =
   operation `op_id`, beneficiary color/user, `amount_secs: 120`,
   `basis_server_seq`, `clock_application`), folded on replay into a
   per-game ledger (`pending | applied | waived_no_clock`) that snapshots
   carry — surviving restart/replay/reconnect by construction. Clocks
   live: applied in the claim operation's fold (`applied_at_persist`),
   reproduced exactly once by replay. Clocks not yet live: entry stays
   `pending`; first session load after enablement appends persisted
   `clock_penalty_applied` events (own envelope/`server_seq`/
   `game_version`) before accepting commands — replay then shows
   `pending → applied` and can never re-apply; duplicate applications are
   fold no-ops. No-clock (unlimited) games record `waived_no_clock`: a
   game played with clocks disabled is a **documented MVP deviation**
   from full FIDE §9.5.3 penalty behaviour (P3 ships clocks with claims,
   so deferral is contingency only). Time control is fixed per game at
   creation; clock-module enablement is deployment-level.
3. **Outcome-D persistence & crash recovery (multiplayer.md §7.1–§7.4;
   ADR-0005 §1–§3).** Chosen mechanism: **operation envelopes** — every
   command's effects persist as one unit (`{op_id, cmd_id?, base_*,
   events[...]}` with consecutive seqs): file provider = one framed JSONL
   line + fsync (all-or-nothing visibility from framing/torn-tail
   truncation, not fsync alone); PG = one transaction inserting all event
   rows (`GameRepository::append_operation`). Crash table (§7.3) covers
   all four boundaries: before either event / mid-envelope (torn line or
   uncommitted tx ⇒ **neither** event visible, claim resubmittable) /
   after both before ack (both recovered via reconnect delta; ack loss
   loses nothing) / after ack (identical). Replay validates each envelope
   (unique `op_id`, consecutive seqs, consistent version folds) and fails
   loudly on corruption; snapshots land only on envelope boundaries.
4. **Repetition identity (multiplayer.md §5.7 `RepetitionKey`; overview
   §4; roadmap P1).** Counting compares placement + side to move +
   castling **availability** (rights not yet lost, regardless of
   this-turn castling legality) + en-passant availability **only where a
   legal en-passant capture exists** (a FEN en-passant square with no
   capturable pawn, or with only an illegal — e.g. pinned — capture, is
   normalized away; the Zobrist hash is over the normalized key, decided
   by chess-core legality). Halfmove/fullmove/clocks excluded. P1 tests:
   castling lost-and-restored placement ⇒ not repetition; rights-held-
   but-unplayable ⇒ equal; en-passant unavailable/illegal-capture ⇒
   ignored, legal capture ⇒ distinguishing; side-to-move distinguishes;
   counter-only differences do not.

**Tests:** roadmap P1 (repetition-identity suite above) and P3 (A both
modes board+`pos_version` unchanged; C `pos_version` unchanged; D exactly
one move / `pos_version` +1 once; `server_seq` +1 per persisted event
incl. `clock_penalty_applied`; deferred penalties survive recovery and
apply exactly once; outcome-D recovery at all four crash boundaries;
reconnect snapshot/delta consistency after recovery) — mirrored in
multiplayer.md §10 (chess-core, game-server, integration, E2E rows).

**Files changed in round 6:** `multiplayer.md` (§5.2–§5.5, §5.7, §6, §7,
§8 note, §10), `overview.md` (§4, §8.1, §8.3), `implementation-roadmap.md`
(P1, P3), `decisions/0002-chess-rules-library.md` (P1 suite wording),
`decisions/0005-persistence.md` (§1–§3 envelopes), `decisions/0006-
protocol-and-auth.md` (D-3), `review-notes.md`. **No change** to
ADR-0001/0003/0004/0007/0008, `platform-support.md`, any Rust source,
`Cargo.toml`/`Cargo.lock`, dependencies, or configuration.

**Remaining unresolved:** no new architectural decisions opened by round
6. Pre-existing gates stand unchanged: ADR-0002 and ADR-0008 still require
explicit project-owner approval; P0 spikes S-S1/S-S2 still pending at P0;
the §6 clock-recovery clamp value remains a recorded config decision.
Stopped here — **no Phase 0 / implementation work started; awaiting
explicit project-owner approval.**

---

## 11. Final protocol, versioning and persistence consistency round (round 7)

Documentation-only tightening of the round-6 architecture (no source,
manifests, dependencies, or configuration touched; no implementation phase
begun; FIDE draw-claim semantics, repetition identity, rules-library and
AI-engine decisions all preserved). Round-6 wording superseded by this
round: "`game_version` increments by exactly 1 per persisted non-position
state transition" (now per committed logical operation) and "outcome B …
the ack carries no `applied_*` fields" with nothing else (B now carries
the current triple). All other round 1–6 decisions stand.

1. **`game_version` counting rule (multiplayer.md §5.2, §5.7 table; ADR-0006
   D-3).** Chosen: **+1 per committed logical operation (envelope) iff its
   fold changes any non-position state, at most +1 per envelope** however
   many non-position transitions it folds (outcome D whose move also ends
   the game: terminal + ledger insertion ⇒ +1 total). `server_seq` stays
   +1 per persisted event including inside envelopes; `pos_version` +1 iff
   a move is applied (== applied-move count). A normative per-operation
   increment table now covers creation (all-zero, Waiting), `start`
   (+1/+0/+1), plain move (+1/+1/0), game-ending move (+1/+1/+1), claims
   A (+1/0/+1), B (0/0/0), C (+1/0/+1), D (+2/+1/+1), resign and timeout
   (+1/0/+1 each), penalty born-applied/waived (counted in the C/D
   envelope), deferred `clock_penalty_applied` (+1/0/+1 per entry
   envelope),    offer/accept, other terminal transitions, and ephemeral
   clock changes (ticks/display/pause: nothing persisted, §6)).
2. **Outcome-B acknowledgements (multiplayer.md §5.2 ack row, §5.4, §5.5,
   §5.7 B, §8).** B persists nothing and its error ack carries no
   `applied_*`; instead it carries the **current triple**
   `current_server_seq`/`current_pos_version`/`current_game_version` —
   authoritative values at rejection time, never incremented. All
   non-persisting rejections (stale/illegal/turn) follow the same shape.
   Clients distinguish by error code: `stale` ⇒ position behind ⇒ rollback
   + resync; other rejections (B included, position precondition matched)
   ⇒ inadmissible-but-in-sync when the triple equals the client's
   last-applied values (no rollback for B — intended moves are never
   optimistically applied — and no snapshot); triple ahead ⇒ delta resync
   via `hello.last_seq`, snapshot only per the existing §5.3 rule. No
   event is created to acknowledge an inadmissible request.
3. **File envelope framing & recovery (multiplayer.md §7.1–§7.4; ADR-0005
   §2–§3; overview §8.1).** Record format fixed as
   `<len>:<crc32>\t<json>\n` (length **and** CRC-32 IEEE, both verified
   with terminator/parse/chain before folding). Recovery folds up to the
   last record passing all framing + chain checks (consecutive seqs,
   matching `base_*`, unseen `op_id`, consistent version fold); the first
   framing/CRC/length/parse failure truncates that record and all
   following bytes (single-writer sequential appends ⇒ nothing acked can
   follow a torn record), while a framing-valid chain inconsistency fails
   the load loudly. Writer resumes at the truncated EOF reusing the torn
   envelope's never-acked seqs (gapless). Duplicate `op_id`: identical
   payload ⇒ idempotent no-op returning persisted seqs; conflicting ⇒
   `error(persistence)` — in both providers, PG inside the same single
   transaction. fsync remains durability-only; all-or-nothing visibility
   (outcome D entirely or not at all) comes from framing/transaction.
4. **Clock-penalty lifecycle (multiplayer.md §5.7 "Time penalty", §6, §7.5).**
   Born states are now explicit from `clock_application`:
   `applied_at_persist` ⇒ born `applied` (no separate event; persist →
   fold → ack ordering, crash-safe at both windows); `deferred` ⇒ born
   `pending`, transitioning only via its own persisted
   `clock_penalty_applied` envelope in the ordered catch-up procedure
   (append+fsync **before** fold; crash mid-catch-up resumes the pending
   suffix); `waived_no_clock` ⇒ born waived (no-clock games only; the
   MVP deviation from full FIDE §9.5.3 is retained verbatim). Never-lost/
   never-twice: `penalty_id` = originating `op_id` inside the same
   envelope; claim `cmd_id`s retained un-evicted in-session (§5.5) and the
   applied-`cmd_id` index rebuilt from envelopes on recovery (§7.5) —
   closing the outcome-C retry hole; fold transitions out of `pending`
   only, duplicates are no-ops.

**Tests:** multiplayer.md §10 revised (game-server row: full §5.2-table
coverage incl. D-ending-move `game_version` +1 total, B-ack triple,
claim-`cmd_id` retention + rebuilt index, mid-catch-up crash resume;
framing suite: bad length/CRC/terminator/parse truncation + gapless
resume, loud chain failure, duplicate-`op_id` cases both providers;
integration row: rejected-vs-stale resync flows) and roadmap P3 acceptance
updated to match (framing tests, B triple, catch-up crash/retry cases).

**Files changed in round 7:** `multiplayer.md` (§5.2 incl. new increment
table, §5.4, §5.5, §5.7, §6, §7.1–§7.5, §8, §10),
`implementation-roadmap.md` (P3), `decisions/0005-persistence.md` (§2–§3),
`decisions/0006-protocol-and-auth.md` (D-3), `overview.md` (§8.1),
`review-notes.md`. **No change** to ADR-0001/0002/0003/0004/0007/0008,
`platform-support.md`, any Rust source, `Cargo.toml`/`Cargo.lock`,
dependencies, or configuration.

**Remaining unresolved:** none new. Pre-existing gates stand: ADR-0002
and ADR-0008 still require explicit project-owner approval; P0 spikes
S-S1/S-S2 pending at P0; §6 recovery-clamp value remains a config
decision. Stopped here — **no Phase 0 / implementation work started;
awaiting explicit project-owner approval.**

## 12. File persistence recovery safety review (round 8)

**Superseded (round 7 §7.3):** "first framing/CRC/length/parse failure ⇒
truncate there and all following bytes." A complete record with invalid
CRC/JSON at EOF may be a corrupted **acknowledged** operation; EOF position
does not prove it was never committed, so it must not be silently truncated.

**Decision (normative in multiplayer.md §7.3, round-8 decision table):**
recovery validates the log **read-only** (no mutation during validation, no
writer yet) and classifies the first failing record: **A — incomplete
trailing envelope** (EOF before the complete `<len>:<crc32>\t` prefix,
declared payload length, or terminating `\n`; all preceding records valid;
tail runs to EOF unterminated) ⇒ truncate to its start offset, fsync,
resume writer gapless (never completed/fsync'd/acked, so safe);
**B — complete but invalid envelope** (`\n`-terminated record failing
header/length/CRC/JSON/structure) ⇒ fail that game's load, preserve the log
byte-for-byte, no truncation/skip; **C — chain/semantic inconsistency**
(non-consecutive seqs, invalid base seq/versions, conflicting duplicate
`op_id`, invalid version transition, envelope-invariant violation) ⇒ same
fail-and-preserve. Completeness is judged first (EOF before terminator =
A even if partial bytes also fail CRC/parse); a present terminator makes
the record complete, so length/CRC/JSON failures are B, never A; even at
EOF. Clean EOF after a valid record is success.

**Corruption preservation:** on B/C the original stays read-only in place,
byte-for-byte; recovery performs no copy-repair/truncate/rewrite/rename/
skip; a structured report names game id, path, record ordinal (1-based),
start offset, class, and expected-vs-actual detail; no `GameSession`/per-
game writer is created and the game is quarantined in memory (writer can
never append to the corrupt log; other games unaffected). Resumption needs
explicit operator action — restore from verified backup (or operator-side
manual repair after copying the original aside), then re-validate
read-only from offset 0. CRC-32 remains corruption detection, not
anti-tamper evidence.

**Tests (multiplayer.md §10, roadmap P3):** (1) incomplete final envelope
after interrupted write ⇒ truncate+resume; (2) complete final envelope, bad
CRC ⇒ fail, unchanged; (3) complete final envelope, bad JSON ⇒ fail,
unchanged; (4) earlier-envelope corruption + valid later records ⇒ fail at
first corrupt record, unchanged; (5) valid CRC, invalid chain ⇒ fail,
unchanged; (6) valid log + partial tail ⇒ prior ops recovered, only tail
truncated; (7) every acknowledged operation present after recovery.
Corruption cases assert original bytes unchanged.

**Consistency re-checked (§4):** outcome D still both-events-or-neither
(incomplete record = single framed unit truncated whole; complete-invalid =
loud failure, never a partial fold); PG one-transaction `append_operation`
semantics unchanged and consistent with the logical operation model;
`server_seq`/`pos_version`/`game_version` Round 7 definitions untouched;
clock-penalty replay/exactly-once unchanged (catch-up crash now words as
incomplete/uncommitted class-A); no FIDE draw-claim correction regressed
(A–D outcomes, penalty ledger, repetition identity intact).

**Files changed (round 8):** `multiplayer.md` (§7.2 torn-tail bullet
rewritten as class-A-only; §7.3 recovery bullet replaced by read-only
three-class scan + decision table + corruption-preservation procedure +
writer-resume restatement; §5.7 catch-up crash wording; outcome-D crash
table cases 1–2; §7.4 step 2; §10 file-recovery tests),
`decisions/0005-persistence.md` (§2 recovery rule), `overview.md` (§8.1
recovery summary), `implementation-roadmap.md` (P3 acceptance framing tests
+ outcome-D mid-envelope wording), and this note.

**Remaining unresolved:** none new. Pre-existing gates stand: ADR-0002 and
ADR-0008 approval; P0 spikes S-S1/S-S2; §6 clamp config value. No source,
Cargo, dependency, or configuration files changed. Stopped here — **no
Phase 0 started; awaiting explicit project-owner approval.**

---

## 13. File persistence recovery safety — conservative recovery (round 9)

**Problem (identified in round 8 retrospective):** Round 8 classified *any*
unterminated final envelope as class A and automatically truncated it.
However, EOF before the terminating newline does not independently prove the
operation was never acknowledged — a previously acknowledged and fsynced
record could subsequently be damaged or truncated (external corruption,
filesystem error, partial overwrite). The recovery design must never
silently discard acknowledged operations.

**Decision (Option A — Conservative recovery, normative in multiplayer.md
§7.2–§7.3):** We do **not** introduce a separate commit metadata file or
second fsync (Option B). The log itself is the durability record. An
incomplete trailing envelope is automatically truncated **only when
independent evidence from the log itself proves the operation was never
acknowledged**. Evidence criteria (all must hold):
1. The preceding record is complete and valid.
2. The incomplete tail begins immediately after that record's `\n`
   terminator (no gap).
3. The tail's readable header prefix (`<len>:<crc32>\t` bytes present)
   declares `base_server_seq` equal to the last valid folded `server_seq`
   (i.e., it is the expected next operation).

If any criterion cannot be verified — including when the tail is too short
to read even the length prefix — the log is **preserved byte-for-byte and
the game is quarantined** (class A-ambiguous). A complete record that fails
CRC/length/parse (class B), and any chain/semantic inconsistency (class C),
remain corruption: load fails, log preserved, game quarantined.

**Four-class decision table (§7.3):**
- **A-verifiable** — incomplete tail, all evidence criteria met → truncate,
  fsync, resume writer gapless.
- **A-ambiguous** — incomplete tail, evidence criteria not met → fail load,
  preserve log, quarantine game.
- **B** — complete but invalid envelope (CRC/length/JSON/structure) → fail
  load, preserve log, quarantine game.
- **C** — chain/semantic inconsistency (seq/version/base mismatch,
  duplicate `op_id` conflict, envelope invariant violation) → fail load,
  preserve log, quarantine game.

**Acknowledgement boundary (file provider, §7.2):** An operation is
acknowledged when its framed record has been fully written (`write_all`
returned) **and** the file `fsync` has returned successfully. The `ack` is
sent only after this point. A complete, valid, chain-consistent framed
record in the log **is** the evidence that the operation was acknowledged.

**Failure matrix (10 cases, §7.3 + §10 test plan):**
1. Process crash halfway through writing an uncommitted envelope →
   A-verifiable truncation, prior ops recovered.
2. Process crash after envelope fsync but before ack → complete envelope
   recovered, operation committed.
3. Process crash after ack → complete envelope recovered, operation committed.
4. Unterminated tail caused by later corruption of an acknowledged record
   → A-ambiguous, game quarantined, log preserved byte-for-byte.
5. Complete record with invalid CRC → class B, game quarantined, log preserved.
6. Complete record with invalid JSON → class B, game quarantined, log preserved.
7. Valid CRC but invalid sequence/version chain → class C, game quarantined, log preserved.
8. Envelope referencing missing/invalid base state (invalid
   `base_server_seq`/`base_pos_version`/`base_game_version`) → class C, game
   quarantined, log preserved.
9. Complete valid envelope present but recovery cannot verify fsync completed
   (no separate commit metadata) → treated as committed per log evidence,
   game loads normally.
10. Every acknowledged operation present after recovery —
    corruption/ambiguity cases assert original bytes unchanged.

**Operation-level guarantees retained:**
- Outcome D invariant: both `move` and `draw_claim_failed` recovered
  together, or neither (single framed unit; A-verifiable truncates whole
  envelope; A-ambiguous/B/C = loud failure, never partial fold).
- PG one-transaction `append_operation` semantics unchanged.
- `server_seq`/`pos_version`/`game_version` round-7 definitions untouched.
- Clock-penalty replay/exactly-once unchanged (catch-up crash now classifies
  as A-verifiable/A-ambiguous per evidence).
- No FIDE draw-claim correction regressed (A–D outcomes, penalty ledger,
  repetition identity intact).

**Files changed (round 9):** `multiplayer.md` (§7.2 acknowledgement
boundary + incomplete tail conservative rule; §7.3 four-class decision
table, corruption-preservation procedure updated for A-ambiguous, writer
resume restricted to A-verifiable, outcome-D crash table updated, §7.4
recovery sequence updated, §10 failure-matrix test cases added);
`decisions/0005-persistence.md` (§2 recovery rule updated to conservative
model); `overview.md` (§8.1 persistence summary updated);
`implementation-roadmap.md` (P3 acceptance: round-9 table references,
A-verifiable vs A-ambiguous distinction, outcome-D crash cases);
`review-notes.md` (this section).

**Remaining unresolved:** none new. Pre-existing gates stand: ADR-0002 and
ADR-0008 approval; P0 spikes S-S1/S-S2; §6 clamp config value. No source,
Cargo, dependency, or configuration files changed. **Documentation-only
Round 9 complete. No Phase 0 started; awaiting explicit project-owner
approval.**

---

## 14. File persistence recovery — conservative final correction (round 10)

**Problem (identified in round 9 retrospective):** Round 9's A-verifiable
classification claimed that an incomplete trailing envelope could be
automatically truncated when three criteria were met: (1) preceding record
complete and valid, (2) tail starts immediately after that record's `\n`,
(3) tail's readable header prefix declares the expected `base_server_seq`.
However, these criteria do **not** independently prove the operation was
never acknowledged — a previously acknowledged and fsynced record can
subsequently be damaged or truncated (external corruption, filesystem
error, partial overwrite). An incomplete envelope satisfying all three
criteria could still represent a previously acknowledged operation. The
design must never silently discard acknowledged operations.

**Decision (conservative policy, normative in multiplayer.md §7.2–§7.3):**
For the initial file persistence implementation:

- **No incomplete trailing envelope is ever automatically truncated.**
  Any incomplete tail — regardless of its apparent header bytes — is
  preserved byte-for-byte and the affected game is quarantined for operator
  recovery.
- The A-verifiable / A-ambiguous split is removed. There is now a single
  **class A: Incomplete trailing envelope** (EOF before the complete
  `<len>:<crc32>\t` prefix, declared payload length, or terminating `\n`).
  All class A cases fail recovery, preserve the log, and quarantine the
  game.
- Complete invalid envelopes (class B) and chain/semantic inconsistencies
  (class C) retain their existing corruption behavior: fail load, preserve
  log, quarantine game.
- If automatic partial-tail recovery becomes essential, a separate
  independently durable commit protocol (e.g., a second fsync after a
  commit marker, or a separate metadata file) must be proposed as a future
  architectural decision. Fields within an incomplete envelope cannot prove
  its commit status.

**Terminology correction (multiplayer.md §7.2):** Three distinct states
are now defined:
- **Persisted/committed:** the operation envelope has crossed the
  documented durability boundary (framed record fully written + `fsync`
  returned / transaction committed). This is the source-of-truth state.
- **Acknowledged:** the server has emitted the `ack` message *after*
  persistence succeeded. The `ack` is a notification; the log is the
  durability record.
- **Observed:** the client has received or processed the `ack` / event
  stream.

A complete valid envelope proves the operation was **persisted**. It does
**not** prove the client received the acknowledgement.

**Crash/retry behavior (multiplayer.md §7.2, §7.3 Outcome-D table):**
1. Envelope is persisted (fsync/committed).
2. Server crashes before sending acknowledgement.
3. On restart, the operation is recovered (complete valid envelope present).
4. Client retry is handled idempotently using the persisted `op_id`.
5. Client synchronization discovers the already-persisted result.

The persistence-before-acknowledgement ordering is unchanged.

**Updated recovery matrix (multiplayer.md §7.3):**

| Scenario | Outcome |
|---|---|
| Incomplete tail after interrupted write | Quarantine; preserve bytes |
| Incomplete tail from later corruption of acknowledged record | Quarantine; preserve bytes |
| Complete valid envelope after fsync but before acknowledgement | Recovered as committed; retry idempotent |
| Complete valid envelope after acknowledgement | Recovered as committed |
| Complete invalid envelope (bad CRC/JSON/structure) | Quarantine; preserve bytes |
| Chain/semantic inconsistency | Quarantine; preserve bytes |

**Tests updated (multiplayer.md §10, roadmap P3):**
- An incomplete tail with a readable, apparently valid header is quarantined.
- An incomplete tail whose header is also incomplete is quarantined.
- An incomplete tail after a valid prior envelope preserves the entire original file.
- A persisted operation whose acknowledgement was never sent is recovered.
- Retrying that operation ID does not append a duplicate operation.
- Previously acknowledged operations remain present.
- No recovery path silently truncates an incomplete envelope.
- Outcome-D all-or-nothing tests retained.

**Consistency verified:** `server_seq` gapless among committed events;
`pos_version`/`game_version` semantics unchanged; Outcome D remains one
atomic operation; clock-penalty replay exactly-once; PostgreSQL
transaction semantics unchanged; FIDE draw-claim behavior and repetition
identity unchanged; per-game quarantine isolated from other games.

**Files changed (round 10):** `multiplayer.md` (§7.2 terminology +
incomplete-tail conservative rule; §7.3 three-class decision table,
corruption-preservation, writer resume, Outcome-D crash table, §7.4
recovery sequence, §10 test plan), `decisions/0005-persistence.md` (§2
recovery rule), `overview.md` (§8.1 persistence summary),
`implementation-roadmap.md` (P3 acceptance: round-10 table, class A
quarantine, no A-verifiable truncation), `review-notes.md` (this section).

**Remaining unresolved:** none new. Pre-existing gates stand: ADR-0002 and
ADR-0008 approval; P0 spikes S-S1/S-S2; §6 clamp config value. No source,
Cargo, dependency, or configuration files changed. **Documentation-only
Round 10 complete. No Phase 0 started; awaiting explicit project-owner
approval.**
---

## 15. Phase 1 Milestone 5 completion — ChessGame aggregate and a defect found in M1 castling translation (round 11)

**Scope:** Phase 1 M5 only (owner-authorized): the `ChessGame`
domain aggregate in `crates/chess-core`, its integration test suite,
Phase 1 documentation close-out, and final validation. No Phase 2,
multiplayer, backend, `packages/*`, or new-crate work.

**Delivered:**

- `ChessGame` (`src/game.rs`) is now the authoritative rules-level
  game aggregate: it owns a single `GameHistory`; the current position
  is always the last history snapshot (no duplicate mutable board
  state); `move_count()` is derived from the history ply (no stored
  protocol/version counter, per D5a). Construction: `new`,
  `from_board`, `from_fen`; evolution: `apply_move`,
  `apply_draw_claim`; queries: `status`, `is_terminal`, `result`,
  `claimable_draws`, `evaluate_draw_claim`, `moves`, `positions`,
  `position_at`, `halfmove_clock`, plus
  `reconstruct`/`reconstruct_from_fen` (aggregate-level wrappers over
  the approved M2 `GameHistory` reconstruction, required by the plan's
  reconstruction-equivalence test). The obsolete `GameState` public API
  was removed without a compatibility alias (no downstream consumers;
  decision D5).
- Terminal-state enforcement is delegated to the approved M2/M3
  behavior: ended games reject further moves (`GameAlreadyOver`) and
  further claims (`Inadmissible { GameAlreadyOver }`); precedence
  (mate/stalemate before automatic draws; mate over the 75-move rule
  on the same applied move) is unchanged; claimable threefold/fifty-move
  conditions remain non-terminal.
- `tests/game_model.rs` (27 tests): construction, move-application
  invariants, terminal games, all five mandatory draw-claim outcomes,
  reconstruction equivalence (standard and non-standard FEN), and
  seeded playout invariant checks with the inline deterministic
  `XorShift64` RNG (D8; no `proptest`).
- `crates/chess-core/AGENTS.md`, `docs/architecture/overview.md` (§1
  update note, §10 ADR-0003 status, duplicate ADR-0008 row removed),
  `docs/architecture/implementation-roadmap.md` (P1 status block), and
  `PHASE_1_REPORT.md` updated/created.

**Defect found during M5 (in previously approved M1 code) and fixed:**

The M1 castling translation in `src/convert.rs` was **not
piece-aware**. The engine encodes castling as "king captures rook"
(`e1h1`/`e1a1`); the public UCI form is the king's destination
(`e1g1`/`e1c1`). `translate_engine_castle`/`translate_public_castle`
matched those square pairs for **every** piece. When a non-king piece
occupied e1/e8 and could reach a1/h1/g1/c1 (e.g. a promoted queen —
reachable in ordinary play), its genuine `e1a1`/`e1h1` moves were
mistranslated into `e1c1`/`e1g1`: `legal_moves()` then contained
duplicate entries and lost the real corner moves, SAN parsing failed
with a false "ambiguous" error, and `apply` could move the piece to
the wrong square. The M5 seeded-playout invariant "SAN/UCI behavior
remains valid" exposed it at ply 175 of seed `0x1234_5678_ABCD`
(position `2B5/8/8/1N6/5k2/1K1Rp3/P3R2r/4q3 b - - 0 88`, black queen
on e1). Engine-level comparison proved the divergence (engine: `e1a1`
+ `e1h1` present, no duplicates; wrapper: duplicates, corners
missing).

**Fix:** `move_from_engine`/`move_to_engine` now take the moving
piece and apply the castling translation only for `Piece::King`; all
other pieces pass through untranslated. `legal_moves` forwards the
`PieceMoves` piece; `apply` forwards the piece on the move's source
square. Regression test:
`tests/m1_verification.rs::non_king_back_rank_moves_are_not_translated_as_castling`
(white and black mirrors: no duplicates, corner moves present exactly
once, `apply` lands the piece on the public destination). After the
fix, the wrapper's move set is identical to the engine's for the
trigger position, and the full workspace suite passes.

**Why this did not invalidate M1–M4 acceptance:** perft reference
values (startpos d1–5, Kiwipete d1–5 incl. the release gate
193,690,690) are unaffected — the trigger requires a non-king piece on
e1/e8 with those corners reachable, which does not occur in the perft
positions at the tested depths; M1–M4 unit/integration tests use
positions without the trigger. The defect was a latent correctness
bug, not a regression introduced by M5.

**Validation (actual results, 2026-12-13):** `cargo fmt --all --
--check` clean; `cargo check --workspace` OK (8 pre-existing workspace
manifest warnings: unused `axum`, `chess-core`, `futures`, `serde`,
`serde_json`, `tokio`, `tower`, `uuid`); `cargo test --workspace` all
green (chess-core: 43 lib + 3 facade + 27 game_model + 19
history_repetition + 7 m1_verification + 24 san + 30 status_and_draws,
1 ignored perft); `cargo clippy --workspace --all-targets
--all-features` exit 0 (chess-core: 1 pre-existing warning
`san.rs:330` manual_contains — M4 code, untouched in M5; `packages/ui`
template: 1 redundant-closure warning); `cargo check -p chess-core
--target wasm32-unknown-unknown` OK; `cargo doc -p chess-core
--no-deps` OK; `cargo test --release -- --ignored` →
`perft_kiwipete_depth_5_release ... ok` (asserts 193,690,690).

**Files changed (round 11):** `crates/chess-core/src/{game,board,convert,lib}.rs`,
`crates/chess-core/tests/{game_model,m1_verification,facade_boundary}.rs`,
`crates/chess-core/AGENTS.md`, `docs/architecture/overview.md`,
`docs/architecture/implementation-roadmap.md`, `PHASE_1_REPORT.md`
(new), `review-notes.md` (this section).

**Remaining unresolved:** none new. Pre-existing notes stand:
ADR-0008 approval gate; dead-position detection limited to the four
approved cases (explicitly not complete FIDE detection); PGN deferred
to Phase 5 (D4c); identity/seats/clocks deferred to Phase 3 (D5a).
**Round 11 complete. Phase 1 (M1–M5) finished; Phase 2 not started;
awaiting explicit project-owner review and approval.**

---

## 16. Phase 2 architecture consolidation — rev. 3 authoritative contract and cross-reference audit (round 12)

**Scope:** documentation only — the Phase 2 architecture consolidation:
`multiplayer.md` rev. 3 (authoritative contract), companion ADR revisions
(0003 rev. 2, 0005 rev. 2, 0006 rev. 3, new 0009), `overview.md` rev. 3,
`implementation-roadmap.md` rev. 3, `platform-support.md`, plus a
cross-reference consistency audit and the reference fixes it produced. No
Rust, Cargo, manifest, protobuf, migration, or frontend changes; no
milestone started; nothing marked approved.

**Delivered (rev. 3, carried in this uncommitted working tree):**

- `multiplayer.md` rev. 3: §1 authority map + §1.2 superseded-statements
  table; binary Protobuf over a single `GET /ws/game` (subprotocol
  `chess.v1.protobuf`, §4.1/§4.7); one monotonic per-game `version: u64`
  replaces the rev. 2 three-version scheme (§6.1); DB-enforced idempotency
  (`UNIQUE (game_id, player_id, command_id)`, §8.4); §5.5 draw-offer policy
  and §5.6 claim/automatic-draw evaluation retained; clocks, the FIDE §9.5.3
  +120 s penalty ledger, spectators, Redis, PGN, and the event-log
  persistence model dropped to §13; §9 auth behind `SessionVerifier` /
  `AuthProvider` with the real provider as an open owner decision; §14
  lists the five open owner decisions.
- ADR-0003 rev. 2 (four crates incl. `chess-protocol`; explicit workspace
  membership; the old "no manifest" claim declared obsolete), ADR-0005
  rev. 2 (PostgreSQL authoritative; `games` / `game_players` / `game_moves`
  / `game_commands`; file adapter dev/test only; Redis excluded), ADR-0006
  rev. 3 (Protobuf mandated for Phase 2; `server_seq` / `pos_version` /
  `game_version` superseded), and **ADR-0009 (new)** (auth abstraction;
  upgrade-time enforcement; seated-player authorization checked per command
  inside the §8.2 transaction; client-supplied identity fields forbidden).
- `overview.md` rev. 3 (§1 update note, §10 decision index incl. ADR-0009,
  draw-rule and exclusion summaries aligned to rev. 3),
  `implementation-roadmap.md` rev. 3 (P3 split into M1–M4 with per-
  milestone scope/dependencies/acceptance/exclusions; P4 rewritten as the
  browser-E2E MVP gate; P5 reduced to the real auth provider with
  PostgreSQL moved to P3-M3; P9 Redis marked excluded; rev. 2→rev. 3
  milestone mapping table), `platform-support.md` (rev. 3 references).

**Consistency audit (this round):**

- Every `multiplayer.md §x.y` pointer in `overview.md`,
  `implementation-roadmap.md`, `platform-support.md`, and all ADRs was
  checked against the rev. 3 section map. All ADR-0003/0005/0006/0009
  pointers resolve correctly; stale or mis-pointed references were found
  and fixed (below).
- Stale rev. 2 vocabulary (`server_seq`, `pos_version`, `game_version`,
  `hello`/`welcome`, `events.jsonl`, three-version scheme, Redis roles,
  event-sink) was grepped across `docs/`: all remaining occurrences sit in
  explicitly historical or "superseded" contexts (review rounds 1–11,
  `multiplayer.md` §1.2, the ADR-0005/0006 superseded sections, the
  roadmap mapping table). No live contract text uses them.
- Discovery references are consistent: §3 (server-function lobby/listing),
  §4.3 (private creation + invite/join flow), §13 (initial-release scope),
  and owner decision #5 (invite secret) agree.
- Git provenance check: `crates/chess-core/Cargo.toml` and its workspace
  membership landed in the Phase 0 commit `3b1d545`; the facade
  implementation followed in P1 (M2–M4). ADR-0003 rev. 2's "manifest
  present since Phase 0" is therefore correct; the roadmap P0 "currently
  has no manifest" sentence was a P0-era statement left stale by the rev. 3
  edit — fixed (below).

**Fixes applied (reference-only; no decision text changed):**

1. `multiplayer.md` §1.2 spectator row: superseded-by `§5.5, §6.4` →
   `§5.2, §6.4` (§5.2 carries no-spectators + multi-device seats; §5.5 is
   the draw-offer policy).
2. `multiplayer.md` §1.2 draw-claim row: superseded-by `§5.7` →
   `§5.6, §13` (claim evaluation lives in §5.6; the penalty ledger is
   excluded with clocks per §5.7/§13).
3. `multiplayer.md` §4.3 operation table: `ClaimDraw` evaluated-by
   reference `§5.7` → `§5.6`; `OfferDraw` pending-offer reference `§5.6` →
   `§5.5`; `RespondDrawOffer` accept reference `§5.6` → `§5.5`.
4. `implementation-roadmap.md` P0: the "currently has **no manifest**"
   claim rewritten as a historical note (manifest + membership landed in
   Phase 0 commit `3b1d545`; implementation in P1) and the forward crate
   list completed: `chess-models` + `chess-protocol` at P3-M1,
   `game-server` at P3-M2 (the old text omitted `chess-protocol`).
5. `decisions/0002-chess-rules-library.md` (Approved 2026-12-12): the
   repetition-identity pointer `multiplayer.md §5.7` → `§5.6`. Pointer fix
   only; the approved decision text is unchanged.
6. `decisions/0001-single-axum-server.md`: "Scaling seam preserved:
   `GameRegistry` + event-sink abstraction (multiplayer.md §9)" →
   "`GameRegistry` and the documented distribution seams (multiplayer.md
   §11.2 — documented, not built)". The rev. 2 event-sink abstraction was
   dropped in rev. 3 (§13), and §9 is now the auth section. Consequence
   text only; the single-axum-server decision is unchanged.

**Current ADR statuses (2026-12-13):** Approved — 0002 (cozy-chess),
0007 (Dioxus version). Proposed / pending owner approval — 0001, 0003
(rev. 2), 0004, 0005 (rev. 2), 0006 (rev. 3), 0008 (Arasan), 0009 (new).
The rev. 2-era approval table in §3 above is a historical record and is
left as written; this round supersedes it for status purposes.

**Open owner decisions (`multiplayer.md` §14):** (1) real auth provider;
(2) exact `protoc` version / toolchain pin; (3) archival timing;
(4) color assignment at game creation; (5) invite-secret mechanism.

**Files changed (round 12):** `docs/architecture/multiplayer.md` (§1.2 ×2,
§4.3 ×3), `docs/architecture/implementation-roadmap.md` (P0),
`docs/architecture/decisions/0001-single-axum-server.md`,
`docs/architecture/decisions/0002-chess-rules-library.md`,
`docs/architecture/review-notes.md` (this section). The rev. 3 working
tree additionally carries: `overview.md`, `platform-support.md`,
`decisions/0003`, `decisions/0005`, `decisions/0006`, and new
`decisions/0009-auth-abstraction.md`.

**Remaining unresolved:** the five §14 owner decisions above; the §3
approval table's stale rows are historical and intentionally left as
recorded. **Round 12 complete. The Phase 2 architecture remains Proposed /
pending explicit project-owner approval; no implementation, crate creation,
protobuf generation, or milestone start is authorized by this round.**

---

## 17. Phase 2 documentation reconciliation — Stage 1 (round 13)

**Scope:** documentation-only reconciliation of the committed rev. 3
Phase 2 architecture documentation (HEAD `df8fea1`) against the
implementation roadmap, ADRs, README, platform docs, and the original
project prompts. No Rust, Cargo, manifest, protobuf, migration, or
frontend changes; no milestone started; the architecture remains
**Proposed / pending owner approval** — nothing in this round approves a
decision or starts a milestone.

**Stage 0 gap (recorded, not repaired):** the HEAD commit message is
"PHASE_2_INVENTORY_REPORT.md — Stage 0: Repository Inventory", but the
commit's actual content is the 11-file rev. 3 documentation consolidation
(2065 insertions / 1439 deletions under `docs/architecture/**`), and
`PHASE_2_INVENTORY_REPORT.md` exists neither in the tree nor in history.
The commit is already pushed to `origin/main`, and history rewriting
(amend / rebase / force-push) is forbidden by the Stage 1 constraints, so
the mismatch is recorded here as a Stage 0 gap; the report is not
fabricated retroactively.

**Changes (this round):**

1. `prompts/README.md` + 10 prompt files (`00-project-brief`,
   `01-discovery-and-architecture`, `02-phase-execution`,
   `03-review-and-release`, `architecture/project-architecture`,
   `architecture/multiplayer-architecture`, `backend/game-management`,
   `backend/matchmaking`, `chess-core/pgn-notation`,
   `testing/multiplayer`): added supersession banners — historical
   requirement input, partially superseded by
   `docs/architecture/multiplayer.md` rev. 3 (`pgn-notation`: unscheduled);
   conflicting statements are not normative; original text preserved, none
   deleted. Prompt files verified non-conflicting and left unchanged:
   `backend/websocket-communication.md`, the four `frontend/*.md` files,
   `testing/chess-rules.md`, and the remaining `chess-core/*.md` files.
2. `README.md`: project structure rewritten to the actual repository tree;
   new "Proposed crates (not yet implemented)" block (`chess-models` P3-M1,
   `chess-protocol` P3-M1, `game-server` P3-M2 per ADR-0003 rev. 2);
   `game_clock.rs` removed from the UI example (clocks dropped,
   multiplayer.md §13); PGN import/export marked deferred (P9 backlog);
   "matchmaking requests" replaced by game invitations (public matchmaking
   out of initial-release scope); links to the architecture documents
   added.
3. `platform-support.md`: `redis` clarified as metadata completeness only —
   Redis is excluded from the initial implementation in any role
   (multiplayer.md §13; ADR-0005 rev. 2); its only documented future role
   is the P9 scaling seam (§11.2).
4. `implementation-roadmap.md` (addendum 3a): header status notes the
   reconciliation; the P1 status note and the P9 backlog list locate PGN
   import/export in the **P9 backlog** (the former "deferred to Phase 5"
   pointer is obsolete — P5 is now the auth-provider phase); P4 scope
   annotates owner decision #5's pending recommendation (separate
   high-entropy single-use invitation token, §14 #5); new cross-phase
   **owner-approval gate** bullet (no phase or milestone — including P2,
   P4, P7, P8 — starts without explicit project-owner approval); revision
   history row **3a**.
5. `overview.md`: new **document status convention** block after the
   evidence convention (five classes — authoritative `multiplayer.md`
   rev. 3 → supporting docs → ADRs with explicit statuses → historical
   prompt input → implementation reports / review records; on conflict the
   earlier class wins); §10 now points to the full open owner-decision list
   (1–7) in multiplayer.md §14; review-notes pointer updated
   "(round 12)" → "(rounds 12–13)".
6. `multiplayer.md` §14: expanded from a five-row table to seven
   per-decision entries (Current proposal / Recommendation / Consequences /
   Blocks / Owner approval required), adding **#6 guest-session persistence
   and lifetime** (in-memory dev/test only, lost on restart, never
   production auth; blocks P4 guest profile display) and **#7 production
   operational limits** (message-size caps, per-connection rate limits,
   maximum connections; blocks P3-M4 production readiness). The **#5**
   recommendation (a separate high-entropy single-use invitation token
   instead of the public `game_id` as the sole authorization secret) is
   recorded as pending — §4.3 is unchanged until the owner decides. No
   rev. 3 contract text changed; recommendations are proposals, not
   decisions.
7. `decisions/0003-crate-layout.md`: workspace-member milestone labels
   corrected — `chess-models` `(P3)` → `(P3-M1)`, `game-server`
   `(P3-M1)` → `(P3-M2)` (matching the roadmap P3 split); the `chess-core`
   crate-table entry annotated with PGN `(P9 backlog — deferred per D4c)`.
   The decision itself is unchanged.
8. `crates/chess-core/AGENTS.md`: "PGN remains deferred to Phase 5" →
   deferred per D4c and located in the roadmap **P9 backlog** (the former
   Phase 5 pointer is obsolete).
9. This section.

**Corrections of record:** PGN is deferred per D4c and located in the P9
backlog wherever stated as future work. The round 11 note above ("PGN
deferred to Phase 5 (D4c)"), the round 3 note, and the `PHASE_1_*` reports
are historical records left as written — corrected by this round, not
rewritten. The original prompts' internal phase numbering (e.g. "Phase 5 —
AI and analysis" in `prompts/02-phase-execution.md`) is likewise
historical and covered by their banners; the roadmap P0–P9 sequence is the
only authoritative phase scheme.

**ADR status audit:** no status changes this round. Approved — 0002
(cozy-chess), 0007 (Dioxus version). Proposed / pending owner approval —
0001, 0003 (rev. 2), 0004, 0005 (rev. 2), 0006 (rev. 3), 0008 (requires
explicit owner approval), 0009.

**Validation performed:** all relative `.md` links in the edited documents
(README, `docs/architecture/**`, prompt banners) resolve; milestone IDs
used are within the defined set (P0–P9, P3-M1…M4); §14 decision headings
numbered 1–7 and the §14 references from the roadmap and overview match;
ADR statuses are consistent across the ADR files, overview §10, and this
file; no remaining future-work "Phase 5" references outside the historical
records and banner-covered prompts.

**Files changed (round 13):** `prompts/README.md` and the 10 prompt files
listed in item 1; `README.md`; `docs/architecture/overview.md`;
`docs/architecture/multiplayer.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/platform-support.md`;
`docs/architecture/decisions/0003-crate-layout.md`;
`docs/architecture/review-notes.md` (this section);
`crates/chess-core/AGENTS.md`.

**Remaining unresolved:** the seven §14 owner decisions (1–7); the Stage 0
commit-message gap recorded above; the ADR-0008 approval gate.
**Round 13 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation, crate creation,
protobuf generation, or milestone start is authorized by this round.**

## 18. Phase 2 architecture — Stage 1.1: contract consistency corrections (round 14)

Owner review of `8d333ab` surfaced internal inconsistencies in the Phase 2
contract documents. This round is **documentation-only**: consistency
corrections so the documents state one coherent contract. No contract
substance changed, no owner decision approved, no milestone started.

**Fixes applied:**

1. **§8.2 transaction ordering** (`multiplayer.md`): the previous sequence
   ran membership/lifecycle/legality/expected-version checks (steps 4–7)
   *before* the `SELECT ... FOR UPDATE` row lock (step 8), contradicting
   §8.3 ("checks read the locked, current row") and §8.4. Rewritten as a
   12-step sequence: idempotency lookup (steps 2–3) → game-row lock
   (4) → membership/authZ (5) → lifecycle (6) → legality (7) →
   expected-version (8) → candidate transition from the locked state (9) →
   atomic persist with CAS (10) → COMMIT (11) → post-commit in-memory
   update + publish (12). The explanation now states why the idempotency
   lookup stays ahead of the lock (it reads `game_commands`, not game
   state), why the lock precedes every state-dependent check, and that the
   CAS is a retained concurrency backstop even though the lock serializes
   per-game commands. The §8.3 invariant table was rewritten against the
   new steps; §8.1, §8.5, §3, §5.5, §6.5, §7.4 and §9.4 step references
   renumbered to match. Idempotency (lookup + DB unique-constraint
   backstop) and durable-before-publish are unchanged in strength.
2. **Guest identity / reconnect model** (`multiplayer.md` §9.3, §9.5,
   §6.6, §12, §14 #6; roadmap P3-M4): §9.3 now carries a **four state
   layers** table — ephemeral connection state; dev/test auth-session
   state (in-memory, lost on restart); stable seeded `PlayerId`
   (deterministic, survives restarts); durable game/seat state (§7) — and
   specifies how two browser test clients get distinct identities (two
   distinct seeded dev credentials), how a page refresh re-establishes the
   same `PlayerId` (cookie survives → `RequestSync` from watermark), and
   how a dev/test server restart does (auth-session layer empty ⇒ 401 ⇒
   re-authenticate with the seeded credential ⇒ same `PlayerId` ⇒ resume
   via the durable seat mapping; single-use tickets are consumed at upgrade
   and are not a restart-recovery path). Seed stability is recorded as a
   dev/test property, not a session-recovery promise; production identity
   remains a real provider (§9.5 note added; decision #1 unchanged). The
   §12 restart E2E row and roadmap P3-M4 acceptance now state the harness
   re-authenticates; §14 #6 clarifies that a restart loses the
   auth-session layer, not the `PlayerId` or durable state, and that
   restart-resume is re-authentication-based, not automatic.
3. **Stale section references** (`multiplayer.md`): §6.2 diagram
   "authorize membership (§9.5)" → §9.4; §8.2 membership step "(§9.5)" →
   §9.4 (now step 5); §3 WS ticket issuance "(§9.4)" → §9.2 (ticket rules
   live in §9.2 item 2). §9.4 item 3 broadened from "mutating commands" to
   "game commands — mutating commands and `RequestSync`", matching §4.3
   sync semantics. Downstream step references fixed in ADR-0005
   (step 8 → 9 + sequence order), ADR-0006 (step 4 → 5), ADR-0009
   (step 4 → 5), `overview.md` (sequence order + steps 10/11 → 11/12),
   and the roadmap (P3-M2 steps 4–7 → 2–8; P3-M3 sequence order; P3-M4
   step 10 → 11 → 11 → 12). Legitimate §9.5 references (real-provider
   prerequisite) were audited and left unchanged. The pre-existing
   "§9.2.2" shorthand in the roadmap/overview (meaning §9.2 item 2; no
   sub-section exists) was noted and left as-is.
4. **Invitation-token timing** (§14 #5; roadmap P3-M1, P3-M2): §14 #5 now
   separates **when the owner must decide** (before the P3-M1
   `.proto`/`chess-models` definitions are finalized — `JoinGame` carries
   the join secret; distinct from the §9.2 WS transport ticket), **which
   interfaces/models must account for it** (`chess-protocol`
   `ClientMessage::JoinGame` §4.2, the §4.3 create/join surface, and a new
   invitation-token type in `chess-models` if adopted), and **when
   issuance, verification, and joining are implemented** (server logic
   P3-M2; product lobby flow P4 over the P3-M4 transport; not P3-M1). The
   separate-token recommendation remains explicitly pending — §4.3 is
   unchanged and nothing is approved. Roadmap P3-M1 gained a timing note;
   P3-M2 scope notes the conditional invitation logic.
5. **P4 release status** (roadmap P4): new **Release status** bullet — P4
   is a **development/test MVP** (two browsers against the in-memory
   dev/test verifier), **not** production-shippable; production readiness
   additionally requires the resolved real auth provider (owner decision
   #1, §9.5, ADR-0009), which lands in **P5**. P3-M4 may be built and
   tested against the dev/test verifier. No phase reordering and no
   production release implied.
6. `multiplayer.md` §14 preamble: round-14 note (consistency corrections
   only; no substance change; recommendations remain proposals). §15
   round-history pointer "rounds 3–12" → "rounds 3–14".

**Corrections of record:** the §8.2 sequence as printed before this round
(checks before row lock) was an error against §8.3/§8.4 and is corrected
here in `multiplayer.md`, `overview.md`, ADR-0005, and the roadmap.
Historical review records (rounds 1–13) and the `PHASE_*` reports are left
as written — corrected by this round, not rewritten.

**ADR status audit:** no status changes this round. Approved — 0002
(cozy-chess), 0007 (Dioxus version). Proposed / pending owner approval —
0001, 0003 (rev. 2), 0004, 0005 (rev. 2), 0006 (rev. 3), 0008 (requires
explicit owner approval), 0009. Only cross-reference and sequence-order
fixes were applied to the ADRs.

**Validation performed:** every `§8.2 step` / `steps N–M` reference across
`docs/` was grepped and renumbered against the new 12-step sequence; all
§9.4/§9.5 references audited (membership authZ vs real-provider
prerequisite); the §8.2 sequence now matches the §8.3 invariant table and
the §8.4 backstop wording; the §9.3 layers match §6.3/§6.4, §7.7, §9.1–
§9.2, and §14 #6; the roadmap/overview sequence summaries match §8.2;
relative Markdown links in the edited files resolve.

**Files changed (round 14):** `docs/architecture/multiplayer.md`;
`docs/architecture/overview.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/decisions/0006-protocol-and-auth.md`;
`docs/architecture/decisions/0009-auth-abstraction.md`;
`docs/architecture/review-notes.md` (this section).

**Remaining unresolved:** the seven §14 owner decisions (1–7) — #5
(invitation-secret shape) and #6 (restart-resume model) are clarified but
not decided; the ADR-0008 approval gate.
**Round 14 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation, crate creation,
protobuf generation, or milestone start is authorized by this round.**

## 19. Phase 2 architecture — Stage 1.2: idempotency and roadmap consistency (round 15)

Documentation-only round. Owner review of commit `6a7644f` found three
remaining architecture inconsistencies; this round corrects them in the
contract documents. No implementation milestone is authorized; the
architecture remains **Proposed / pending owner approval**.

1. **Concurrent idempotency retry race** (§8.2–§8.5; roadmap P3-M2/M3/M4;
   `overview.md`; ADR-0005/0006/0009): the early idempotency lookup (step
   2) was a fast path only — two identical concurrent requests could both
   miss it; the second then acquired the game-row lock **after** the first
   committed, failed the expected-version check, and returned
   `STALE_VERSION` instead of replaying the stored result. The §8.2
   sequence now **repeats the idempotency lookup after the row lock** (new
   step 5). The sequence grew from 12 to 13 steps; renumbering: membership
   5→6, lifecycle 6→7, legality 7→8, expected-version 8→9, compute 9→10,
   atomic persist 10→11, commit 11→12, publish 12→13. The
   `UNIQUE (game_id, player_id, command_id)` constraint is retained as the
   final safeguard against concurrent duplicate insertion. §8.3 invariant
   table, §8.4 (race explanation + both mechanisms + retained
   conflicting-payload rule), and §8.5 (step 13 never runs) updated to
   match. All downstream `§8.2 step` references renumbered: multiplayer.md
   §3, §5.5, §6.5, §7.4, §8.1, §9.4, §10; `overview.md` (sequence summary
   + durability steps 12/13); ADR-0005 (enforcement table + sequence
   bullet), ADR-0006, ADR-0009 (membership check step 6); roadmap P3-M2
   (steps 2–9), P3-M3 (sequence + acceptance), P3-M4 (step 12 → 13).

   **Concurrency test scenario (explicit, §12 Concurrency row + P3-M3
   acceptance):** two identical requests with the same
   `(game_id, player_id, command_id)` and the same payload arrive
   concurrently; the first request commits; the second **replays the
   original stored result via the post-lock re-lookup (§8.2 step 5) — not
   `STALE_VERSION`**; exactly one move and one version increment are
   committed. The conflicting-payload scenario is retained: the same
   idempotency key with a different payload is rejected `DUPLICATE_COMMAND`
   at either lookup (step 3 or 6), never replayed. Durable-before-publish
   is unchanged: acknowledgment and publication only after commit (step
   13).
2. **In-memory vs PostgreSQL concurrency** (new §8.7; roadmap P3-M2/P3-
   M3): the §8.2 sequence is the normative contract, and its requirements
   are now split into **behavioral invariants** (logical per-game command
   ordering; idempotent replay including concurrent identical retries;
   expected-version check against the latest committed state; monotonic
   version; durable-before-publish per the implementation's persistence
   guarantee) and **PostgreSQL-specific mechanisms** (transactions,
   `SELECT ... FOR UPDATE`, compare-and-swap, `UNIQUE` constraints, atomic
   multi-table commit — P3-M3 only). P3-M2 provides serialization with a
   **per-game keyed mutex (or equivalent)** and runs the step 2–9 checks
   inside the critical section; it explicitly does **not** implement
   PostgreSQL locking or durable persistence ("durable" there = recorded
   in the authoritative in-memory state, no guarantee beyond process
   lifetime). P3-M3 implements the full SQL form; the file adapter follows
   the same contract via whole-document atomic replacement. Roadmap P3-M2
   scope/acceptance/exclusions and P3-M3 scope/acceptance updated to
   reflect the distinction; both implementations must satisfy the same
   observable command, version, idempotency, and durable-before-publish
   semantics appropriate to their persistence guarantees.
3. **PGN and P5 roadmap reconciliation** (roadmap P1, P9; full-roadmap
   audit): P1 **scope** no longer includes PGN import/export — marked
   deferred to the P9 backlog (decision D4c); P1 **acceptance** no longer
   requires PGN round-trips (marked deferred, not an acceptance
   requirement); the P1 **risk** note reworded — the cozy-chess PGN gap is
   moot for P1, and a facade-over-SAN+history implementation would apply
   only if PGN is ever promoted from the backlog. PGN now consistently
   appears as P9 backlog (P1 status note + P9 entry). The phase map already
   describes P5 as **Auth provider**; every roadmap P5/PostgreSQL
   reference was audited and is consistent with PostgreSQL introduced at
   P3-M3 and P5 as the real-auth-provider phase (revision-history rows are
   historical records and left as written). Phase 1 implementation and the
   `PHASE_1_REPORT.md` are untouched.

**Corrections of record:** the round-14 12-step §8.2 sequence fixed the
lock-before-checks ordering but left the concurrent identical-retry race
open (early-lookup miss ⇒ `STALE_VERSION` instead of replay); corrected
here with the post-lock re-lookup. Historical review records (rounds 1–14)
and the `PHASE_*` reports are left as written.

**ADR status audit:** no status changes this round. Approved — 0002
(cozy-chess), 0007 (Dioxus version). Proposed / pending owner approval —
0001, 0003 (rev. 2), 0004, 0005 (rev. 2), 0006 (rev. 3), 0008 (requires
explicit owner approval), 0009. Only cross-reference fixes were applied to
the ADRs.

**Validation performed:** §8.2, §8.3, §8.4, and §8.5 verified to agree on
idempotency and concurrency behavior; every `§8.2 step` / `steps N–M`
reference across `docs/` re-grepped and renumbered against the 13-step
sequence; the concurrent duplicate-request scenario is explicitly specified
(§12 Concurrency row, §12.1, roadmap P3-M3 acceptance); P3-M2 and P3-M3
concurrency descriptions verified distinct and technically accurate
(§8.7 ↔ roadmap); the roadmap searched for obsolete PGN-to-Phase-5 and
Auth+PostgreSQL references — none remain outside historical records;
affected relative Markdown links resolve; the architecture remains
Proposed / pending owner approval.

**Files changed (round 15):** `docs/architecture/multiplayer.md`;
`docs/architecture/overview.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/decisions/0006-protocol-and-auth.md`;
`docs/architecture/decisions/0009-auth-abstraction.md`;
`docs/architecture/review-notes.md` (this section).

**Remaining unresolved:** the seven §14 owner decisions (1–7); the
ADR-0008 approval gate.

**Round 15 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation milestone was started
or is authorized by this round.**

## 20. Phase 2 architecture — Stage 1.3: PostgreSQL concurrency precision (round 16)

**Date:** 2026-12-14. **Scope:** documentation-only precision corrections
found reviewing `dd1444c` (Stage 1.2). No code, no ADR status changes, no
milestone work.

**Issues addressed:**

1. **§8.6 / §8.7 / roadmap P3-M2 reconciliation.** The old §8.6 claimed
   concurrency was controlled by "database transactions + version CAS +
   unique constraints **only**", contradicting §8.7's in-memory P3-M2
   keyed mutex. §8.6 is retitled "Concurrency mechanisms; no distributed
   locks" and now names one mechanism per implementation at the §8.2
   step-4 serialization point: P3-M2 = process-local per-game keyed mutex
   (explicitly **not** a PostgreSQL row lock); P3-M3 = PostgreSQL
   transaction + `SELECT ... FOR UPDATE` row lock + version CAS +
   `UNIQUE` constraints. Both preserve the 13-step ordering; only the
   step-4 mechanism differs. §8.7's P3-M2 paragraph and the roadmap
   P3-M2 scope entry were updated to match — the ambiguous "row lock"
   wording in P3-M2 is replaced by the logical per-game serialization
   mechanism.
2. **Isolation level (P3-M3).** §8.4 (plus a §8.2 note, the roadmap
   P3-M3 scope/acceptance, the overview sequence summary, and ADR-0005)
   now specifies **READ COMMITTED** transactions, with the rationale:
   per-statement snapshots plus `FOR UPDATE`'s latest-version re-read make
   a command committed while this transaction waited for the row lock
   visible to the step-5 post-lock re-lookup. The document explicitly
   declines to claim identical re-lookup behavior under REPEATABLE READ
   (fixed snapshot) or SERIALIZABLE (conflict abort). Deadlocks (`40P01`)
   and serialization failures (`40001`) are retried as the **entire §8.2
   sequence in a fresh transaction preserving the original `command_id`
   and payload**; retries are bounded and exhaustion maps to
   `INTERNAL_ERROR` (retryable). No ack or publish before commit (§8.5
   unchanged).
3. **Unique-constraint recovery (§8.4).** The old text implied a
   `23505` violation could simply be "mapped to the idempotent replay
   path". Corrected: PostgreSQL **aborts the whole transaction** on an
   unhandled violation — no further statement, including an ordinary
   `SELECT`, may run until the transaction ends. Normative recovery:
   **roll back and re-run the §8.2 sequence in a fresh transaction**,
   whose step-2 lookup finds the committed row (replay or
   `DUPLICATE_COMMAND`); an explicit-savepoint alternative is noted as
   valid but not chosen. The per-game row lock makes the step-5 re-lookup
   the expected duplicate-retry path; the constraint is a defensive
   backstop. ADR-0005's idempotency row and recovery bullet match.

**Cross-document consistency:** §8.2 note ↔ §8.4 isolation/recovery ↔
§8.6/§8.7 mechanism split ↔ roadmap P3-M2/P3-M3 scope and acceptance ↔
overview sequence summary ↔ ADR-0005 all agree; no other document
references the old §8.6 wording; historical rounds 3–15 untouched; the
architecture remains Proposed / pending owner approval; no ADR status
changed (cross-references only).

**Files changed (round 16):** `docs/architecture/multiplayer.md`;
`docs/architecture/overview.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/review-notes.md` (this section).

**Remaining unresolved:** the seven §14 owner decisions (1–7); the
ADR-0008 approval gate.

**Round 16 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation milestone was started
or is authorized by this round.**

## 21. Phase 2 architecture — Stage 1.4: final concurrency wording alignment (round 17)

**Date:** 2026-12-14. **Scope:** documentation-only wording alignment found
reviewing `cfe274b` (Stage 1.3). No code, no ADR status changes, no
milestone work.

**Issues addressed:**

1. **P3-M2 acceptance no longer claims SQL CAS.** The roadmap P3-M2
   acceptance entry said "version CAS + monotonicity (§6.1)", implying
   SQL compare-and-swap testing at the in-memory milestone. Replaced with
   **expected-version validation + monotonic version progression under the
   per-game keyed mutex**, with SQL CAS explicitly **required and tested in
   P3-M3** (§8.7). The §12 Unit (game-server) row was aligned to match.
2. **File-adapter read-modify-write serialization made explicit.**
   `multiplayer.md` §7.7 and ADR-0005 §3 now specify that the file adapter
   serializes each game's full read-modify-write cycle — document load,
   idempotency lookup (§8.2 steps 2 and 5), validation, candidate-
   transition computation, and the atomic replacement — under the
   **process-local per-game keyed mutex (or equivalent)**, the file
   adapter's counterpart of the PostgreSQL row lock. The mutex is
   explicitly stated to provide **no PostgreSQL transaction semantics and
   no cross-process guarantee**; the single-process limitation bullet now
   notes the mutex serializes within one process only. The §8.7 P3-M3
   paragraph and roadmap P3-M3 scope entry were aligned. File adapter
   remains dev/test only.
3. **§8.3 CAS wording clarified.** The old §8.3 text implied a concurrent
   loser's `expected_version` "fails the CAS". Corrected: once the
   serialization point is held, the **step-9 expected-version check against
   the locked row is the normal stale-command rejection mechanism**
   (`STALE_VERSION`); the **step-11 CAS is a defensive persistence
   safeguard** against unexpected concurrent modification and should never
   fire while the serialization mechanism is in place. The §8.2 explanation
   paragraph, the §12 Concurrency and §12.1 rows, the roadmap P3-M3
   acceptance entry (stale command ⇒ `STALE_VERSION` at step 9; SQL CAS
   tested as the defensive safeguard), and the ADR-0005 monotonic-version
   row were aligned. P3-M3 retains explicit SQL CAS requirements and
   tests.

**Cross-document consistency:** §8.2 explanation ↔ §8.3 table ↔ §8.6/§8.7
mechanism split ↔ §7.7/ADR-0005 file adapter ↔ roadmap P3-M2/P3-M3 scope
and acceptance ↔ §12 rows all agree; historical rounds 3–16 untouched;
affected relative Markdown links resolve; the architecture remains
Proposed / pending owner approval; no ADR status changed.

**Files changed (round 17):** `docs/architecture/multiplayer.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/review-notes.md` (this section).

**Remaining unresolved:** the seven §14 owner decisions (1–7); the
ADR-0008 approval gate.

**Round 17 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation milestone was started
or is authorized by this round.**

## 22. Phase 2 architecture — Stage 1.5: final adapter and CAS consistency (round 18)

**Date:** 2026-12-14. **Scope:** documentation-only consistency corrections
identified reviewing `a6ed042` (Stage 1.4). No code, no ADR status changes,
no milestone work.

**Corrections applied:**

1. **§7.7 file-adapter critical section spelled out in full.** The
   read-modify-write serialization bullet now enumerates the complete
   critical section under the process-local per-game keyed mutex (or
   equivalent), in order: (1) loading the current game document;
   (2) idempotency lookup (§8.2 steps 2 and 5); (3) membership and
   lifecycle validation; (4) expected-version validation (§8.2 step 9);
   (5) candidate-transition computation; (6) the atomic replacement; and
   (7) updating visible in-memory state and publishing **only after the
   replacement succeeds** (the file-adapter form of "durable before
   visible", §8.5). It now states explicitly that the atomic rename
   guarantees **file visibility, not command serialization** —
   serialization comes solely from the mutex. Dev/test-only status,
   single-process limitation, no cross-process locking, and no PostgreSQL
   transaction semantics are preserved.
2. **ADR-0005 §3 and roadmap P3-M3 aligned with §7.7.** The ADR-0005
   read-modify-write serialization bullet now mirrors the full critical
   section and the visibility-vs-serialization clarification; the roadmap
   P3-M3 file-adapter scope entry lists the same steps. All three refer to
   the same mechanism (process-local per-game keyed mutex).
3. **§8.3 stale-version explanation sharpened.** Added that a **zero-row
   CAS result is not the normal concurrency-loser path** under the
   prescribed locking sequence — the normal rejection is the step-9
   expected-version check taken after the serialization mechanism is held
   and the current version read; the step-11 CAS is the defensive
   PostgreSQL persistence safeguard. §8.2, §8.3, §8.6, §8.7, ADR-0005, and
   the roadmap P3-M2/P3-M3 entries agree.
4. **P3-M2 acceptance re-verified** (Stage 1.4 correction confirmed in
   place): expected-version validation + monotonic version progression
   under the keyed mutex; concurrent command serialization and idempotent
   retry behavior covered; **no SQL CAS requirement** — SQL CAS and its
   database-specific tests are required and tested in P3-M3 only. The §12
   Unit (game-server) description matches.

**Cross-document consistency:** §7.7 ↔ ADR-0005 §3 ↔ roadmap P3-M3 scope
describe the same critical section; §8.2 ↔ §8.3 ↔ §8.6/§8.7 ↔ ADR-0005 ↔
roadmap P3-M2/P3-M3 agree on the step-9/step-11 split; historical rounds
3–17 untouched; affected relative Markdown links resolve; the architecture
remains Proposed / pending owner approval; no ADR status changed.

**Files changed (round 18):** `docs/architecture/multiplayer.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/review-notes.md` (this section).

**Remaining unresolved:** the seven §14 owner decisions (1–7); the
ADR-0008 approval gate.

**Round 18 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval; no implementation milestone was started
or is authorized by this round.**

## 23. Phase 2 architecture — Stage 2.0: owner decisions approved and recorded (round 19)

**Date:** 2026-12-14. **Scope:** documentation-only recording of the
owner-approved Phase 2 recommendation package (`multiplayer.md` §14,
approved 2026-12-14) and alignment of the architecture documents for
P3-M1 readiness. No code, no manifests, no migrations, no generated
files, no CI changes. Historical rounds 1–18 are preserved untouched.

**Owner decisions recorded (all approved 2026-12-14):**

1. **Authentication provider** — real-provider integration deferred to
   **P5**; P3-M1–M3 proceed against the `SessionVerifier` abstraction +
   in-memory dev/test implementation; P3-M4 is buildable/testable with
   the in-memory verifier; production readiness requires a real provider.
   Provider *selection* remains an open decision resolved in P5.
   Recorded: `multiplayer.md` §9.5/§14 #1; ADR-0009 rev. 2 (§4, Context,
   constraint list); roadmap P3-M2/M4/P5 + cross-phase gates; overview
   §8.2/§10.
2. **Protobuf compiler** — at P3-M1 start pin the **latest stable**
   `protoc`, record the exact version in the P3-M1 build documentation,
   and enforce it in CI. No version selected in this stage. Recorded:
   `multiplayer.md` §4.6/§14 #2; ADR-0003 (wiring-rules note); ADR-0006
   D-2; roadmap P3-M1 scope.
3. **Finished-game retention** — retain finished games **indefinitely**;
   **no automatic archival or deletion**; manual archival only later if
   operational evidence justifies it. Recorded: `multiplayer.md` §7.8/§14
   #3; ADR-0005 §4 (inline note, no revision bump); overview §8.1;
   roadmap P3-M3 scope.
4. **Player color assignment** — the creator chooses White or Black;
   **White is the default**; recorded consistently in the lifecycle
   (§5.2), the command surface (§4.2 `CreateGame { color }`), and the
   protocol envelope. Recorded: `multiplayer.md` §4.2/§5.2/§14 #4;
   ADR-0006 D-1; roadmap P3-M1/M2 scope.
5. **Invitation security** — adopt a separate high-entropy (≥128-bit
   CSPRNG), **single-use invitation token**; `game_id` is the lookup
   identifier, **not** the join secret; the token is distinct from the WS
   transport ticket (§9.2). Normative definition added as
   `multiplayer.md` **§9.6** (issuance on `CreateGame`, verification and
   single-use consumption on `JoinGame`, hash-only persistence, raw value
   never in logs/snapshots/events; invalid/reused ⇒ `NOT_AUTHORIZED` /
   `invalid_invitation`). Shapes (the `InvitationToken` newtype in
   `chess-models`, protocol fields) are defined at P3-M1; issuance /
   verification / single-use logic lands in **P3-M2**; lobby integration
   remains **P4**. Recorded: `multiplayer.md` §4.2/§4.3/§9.6/§10/§14 #5;
   ADR-0003 (`InvitationToken` in `chess-models`); ADR-0006 D-3/D-5;
   roadmap P3-M1/M2/M3/P4; overview domain model + §8.2.
6. **Guest-session behavior** — dev/test sessions stay **in-memory**, not
   persisted across restarts; seeded identities keep deterministic
   `PlayerId` values; after a restart a client **re-authenticates with
   its seeded credential** and resumes from durable game/seat state —
   **automatic session recovery is not promised**. Recorded:
   `multiplayer.md` §9.3/§14 #6; ADR-0009 rev. 2 (constraint 6);
   roadmap P3-M2 scope + P3-M4 acceptance.
7. **Operational limits** — production readiness requires conservative
   WebSocket message-size caps, per-connection message/request rate
   limits, and a maximum concurrent-connection count, enforced at the
   **axum/server boundary**; thresholds are selected, documented, and
   tested before production release (P3-M4 gate). No values invented in
   this stage. Recorded: `multiplayer.md` §11.1/§14 #7; roadmap P3-M4
   scope + owner gate + cross-phase rules.

**ADR revision/status changes:** ADR-0003 → **rev. 3** (multiplayer rev.
4 references, `InvitationToken`, protoc note); ADR-0006 → **rev. 4** (D-1
message-set note, D-2 protoc policy, D-3 token bullet, new D-5);
ADR-0009 → **rev. 2** (deferral approved, guest-session constraint,
companion refs); ADR-0005 — inline retention note only, **no revision
bump**; ADR-0001, 0004, 0008 unchanged. **All remain Proposed** — the
2026-12-14 approval covers the §14 decisions, not the ADRs or the
documents themselves. `multiplayer.md` → **rev. 4**;
`implementation-roadmap.md` → **rev. 4**; `overview.md` → **rev. 4**.

**Reconciled P3-M1 prerequisites:** P3-M1 requires **ADR-0003 rev. 3 +
ADR-0006 rev. 4 approvals — both still Proposed**; the round-19 decision
approvals do not substitute for them. Remaining approval dependencies:
ADR-0001 (P3-M4), ADR-0005 rev. 2 (P3-M3), ADR-0009 rev. 2 (P3-M2),
ADR-0008 (P6), and provider selection at P5.

**Validation:** cross-reference sweep for stale `rev. 3`/`rev. 2` pointers
to the revised documents (historical mentions in revision histories,
milestone-mapping, and past rounds intentionally preserved); Markdown
link targets verified; no source, manifest, migration, generated-file, or
CI changes (`git status` limited to `docs/architecture/`). No tests were
run — documentation-only change.

**Files changed (round 19):** `docs/architecture/multiplayer.md`;
`docs/architecture/implementation-roadmap.md`;
`docs/architecture/overview.md`; `docs/architecture/platform-support.md`;
`docs/architecture/decisions/0003-crate-layout.md`;
`docs/architecture/decisions/0005-persistence.md`;
`docs/architecture/decisions/0006-protocol-and-auth.md`;
`docs/architecture/decisions/0009-auth-abstraction.md`;
`docs/architecture/review-notes.md` (this section).

**Round 19 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval of the ADRs and documents; no
implementation milestone was started or is authorized by this round.**

## 24. Phase 2 architecture — Stage 2.1: InvitationToken contract consistency (round 20)

**Date:** 2026-12-14. **Scope:** narrowly scoped documentation-only
correction to `multiplayer.md` rev. 4 §2. No code, no manifests, no
migrations, no generated files, no CI changes; no security semantics,
milestone boundaries, or previously approved decisions changed.

**Correction:** the §2 crate-boundary table's `chess-models`
responsibility row did not list `InvitationToken`, although ADR-0003
rev. 3 places the newtype in `chess-models`, ADR-0006 rev. 4 (D-3/D-5)
references it, and roadmap rev. 4 assigns its shape to P3-M1. The row now
includes `InvitationToken` (single-use game-join secret, §9.6) and states
it is a **pure application-domain type — not a transport credential and
not a chess-core type**. Existing dependency restrictions are unchanged:
`chess-models` has no internal dependencies and remains forbidden from
`chess-core`, chess rules, DB, and transport types.

**Consistency check:** P3-M1 scope (roadmap: `InvitationToken` newtype in
`chess-models`, `invitation_token` protocol field), ADR-0003 rev. 3,
ADR-0006 rev. 4, and multiplayer.md §9.6 all agree; no other document
required changes. Historical rounds 1–19 preserved untouched.

**Files changed (Stage 2.1):** `docs/architecture/multiplayer.md`;
`docs/architecture/review-notes.md` (this section).

**Round 20 complete. The Phase 2 architecture remains Proposed / pending
explicit project-owner approval of the ADRs and documents; no
implementation milestone was started or is authorized by this round.**

## 25. Phase 2 architecture — Stage 2.2: ADR-0003 rev. 3 and ADR-0006 rev. 4 approved (round 21)

**Date:** 2026-12-14. **Scope:** documentation-only recording of the
project owner's explicit approval of two architecture decision
revisions. No architecture decision or technical contract changed; no
ADR revision numbers changed; no additional ADR approved; no
implementation started.

**Approvals recorded (explicit project-owner approval, 2026-12-14):**

1. **ADR-0003 — Crate Layout, rev. 3** → **Approved**. Status line and
   decision/status history updated in
   `docs/architecture/decisions/0003-crate-layout.md`. Rev. 3 is the
   approved revision (crate layout, dependency rules, `InvitationToken`
   in `chess-models`, protoc-pinning note); no content change, no bump.
2. **ADR-0006 — WebSocket Protocol (Protobuf) and Authentication
   (Abstraction), rev. 4** → **Approved**. Status line and
   decision/status history updated in
   `docs/architecture/decisions/0006-protocol-and-auth.md`. Rev. 4 is the
   approved revision (Protobuf wire protocol, upgrade-time auth
   abstraction, D-5 invitation-token join secret, D-2 protoc pinning,
   D-3 provider deferral); no content change, no bump.

**Gate effect:** these approvals **satisfy the architecture-decision
gates for P3-M1** (roadmap cross-phase rules: M1 requires ADR-0003
rev. 3 + ADR-0006 rev. 4). They do not authorize P3-M1 implementation —
that requires the explicit project-owner approval gate for the milestone
itself.

**Statuses explicitly preserved:** ADR-0001, ADR-0004, ADR-0005 (rev. 2),
ADR-0008, and ADR-0009 (rev. 2) remain **Proposed**; ADR-0002 and
ADR-0007 retain their existing **Approved — 2026-12-12** status. Later
milestone gates are unchanged: P3-M2 requires ADR-0009 rev. 2 approval;
P3-M3 requires ADR-0005 rev. 2; P3-M4 requires ADR-0001 (plus the
resolved real auth provider and operational limits for production
readiness); P6 requires ADR-0008.

**Documents updated:**

- `docs/architecture/decisions/0003-crate-layout.md` — status line,
  date line, approval entry in decision/status history.
- `docs/architecture/decisions/0006-protocol-and-auth.md` — status line,
  date line, approval entry in decision/status history.
- `docs/architecture/implementation-roadmap.md` — P3-M1 dependencies
  (gate satisfied); P3-M2 dependencies (ADR-0009 remains the open gate);
  cross-phase owner-approval gate bullet; per-milestone approval-gate
  list; current ADR status list (0002/0003/0006/0007 Approved; 0001/
  0004/0005/0008/0009 Proposed).
- `docs/architecture/overview.md` — header status note; §10 decision
  index rows 0003/0006; approval-status paragraph.
- `docs/architecture/review-notes.md` — this section.

**Validation:** ADR status declarations and approval histories agree
(0003 rev. 3 / 0006 rev. 4 Approved 2026-12-14); overview and roadmap
reflect both approvals; P3-M1 prerequisites identify ADR-0003 rev. 3 and
ADR-0006 rev. 4 as approved; later-milestone gates intact; historical
mentions of the prior Proposed status (ADR revision-history entries,
multiplayer.md §15 rev. 4 entry, roadmap revision-history rows)
preserved as historical records per repository convention. No tests
were run — documentation-only change.

**Round 21 complete. The architecture documents themselves remain
Proposed / pending owner approval; P3-M1 implementation was not started
and is not authorized by this round.**

## 26. P3-M1 implementation — models & protocol crates (round 22)

**Date:** 2026-12-14. **Scope:** first P3 milestone implementation,
authorized by the owner after the round-21 approvals: `crates/chess-models`
(pure application-domain DTOs) and `crates/chess-protocol` (Protobuf wire
types for `chess.v1`). Documentation and CI accompany the code; no server
logic, no persistence, no transport (roadmap P3-M1 exclusions).
`crates/chess-core` is untouched (no internal dependencies in either new
crate; ADR-0003 rev. 3 wiring rules).

**Delivered:**

- `crates/chess-models` — ID newtypes (`GameId`, `PlayerId`, `CommandId`,
  `GameVersion`; `serde(transparent)`, uuid-backed), `Color`,
  `LifecycleState`, `GameResult`, `PlayerSeat`, `PendingDrawOffer`,
  `ClaimableDraws`, `GameSnapshot` (§6.2), `DrawRule` + the eleven
  `Command`s (§4.2), `MoveAcceptance` / `GameEvent` (§4.4), the §10 error
  taxonomy (`ErrorCode`, `ErrorClassification`, `GameError`), and the
  `InvitationToken` newtype (§9.6 — private inner value, redacting
  `Debug`, so the secret cannot leak through derived output). Dependencies:
  serde + uuid only; serde_json as dev-dependency (§2 crate table).
  Timestamps are **RFC 3339 strings** — the allow-list excludes chrono and
  any date/time crate; parsing belongs to the persistence layer.
- `crates/chess-protocol` — `proto/chess/v1/chess.proto` (package
  `chess.v1`, proto3): `Version` envelopes, all eleven client commands,
  `ClientMessage`/`ServerMessage` oneofs (§4.2), `Snapshot` (§6.2,
  RFC 3339 string timestamps), `ConnectionReady`, `CommandAck`
  (`GameCreated`/`MoveAccepted`/`DrawClaimResult`), `GameEvent`
  (`MoveApplied`), `Error`/`ErrorCode`/`ErrorClassification` (§10), `Pong`.
  Generated types committed at `src/gen/chess.v1.rs` (§4.6); `build.rs`
  regenerates only under `PROTOC_REGENERATE=1` and verifies
  `protoc --version` is exactly `libprotoc 37.0`. Dependencies: prost
  only (build-dependency: prost-build) — no internal deps.
- **protoc pinned at 37.0** (owner-approved decision #2): recorded in
  `docs/protobuf-build.md` with download URL and SHA-256.
- **Tests:** round-trip encode/decode for every named-set message (§12
  row 1), compatibility rules (§4.5: unknown fields ignored both
  directions, minor-version skew tolerated, version constants), serde
  round-trips and wire-name assertions for the models, invitation-token
  redaction (direct and through derived `Debug` containers), and
  `tests/dependency_boundary.rs` in each crate (§2 crate table: manifest
  allow-list enforcement, no internal dependencies).
- **CI:** `.github/workflows/ci.yml` — rust job (fmt, clippy, test) and
  protobuf-check job (install protoc 37.0 with sha256 verification,
  regenerate, `git diff --exit-code` on `src/gen/`).

**Documented interpretations and deferrals (P3-M2 follow-ups):**

- `JoinGame` carries `command_id` + `expected_version` — every mutating
  command does (§4.2); the abbreviated sketch line mirrors the
  `CreateGame` line.
- **No `CancelGame`** — §5.1/§5.3 reference cancellation but §4.2/§4.3
  enumerate exactly eleven commands; modeled as a Resign-like outcome.
  Flagged for P3-M2.
- `GameSummary` (no contract-fixed field list), `GameRecord` (repository
  aggregate, P3-M2/P3-M3), and `ConnectionId` (format unspecified; opaque
  string on the wire) are **deferred** with rationale in the crate docs.
- The ack/event scope is the **named set only** (owner decision): further
  `GameEvent` variants land additively in P3-M2 (§4.5 rule 3). Version
  negotiation logic lives in `game-server` (P3-M2).
- The named-set `CommandAck` carries `GameCreated`, `MoveAccepted`, and
  `DrawClaimResult` — the three results the contract's ack rules name
  (§4.3, §5.6); other accepted commands ack via an empty/absent result.

**Documents updated:**

- `docs/architecture/implementation-roadmap.md` — Phase 3 status
  (P3-M1 complete) and the P3-M1 completion note.
- `docs/protobuf-build.md` — new: protoc pin, developer setup,
  regeneration flow, CI enforcement, bump procedure.
- `.github/workflows/ci.yml` — new: rust + protobuf-check jobs.
- `docs/architecture/review-notes.md` — this section.

**Validation:** `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets`, and `cargo test` green; protobuf regeneration under the
pinned protoc is diff-clean against the committed `src/gen/`;
dependency-direction tests green in both crates. `cargo metadata` lists
the two crates as workspace members with no internal dependencies.

**Round 22 complete. P3-M2 (application foundation, game-server) is not
started and requires the ADR-0009 rev. 2 approval gate.**

## 27. P3-M1 hardening — invitation-token serialization safety and build-script environment tracking (round 23)

**Date:** 2026-12-14. **Scope:** Stage 2.3 — correction of two issues
found in independent review of the P3-M1 implementation (round 22). No
contract change, no ADR revision, no new dependency, no scope expansion:
Protobuf field numbers, the named-set variants, the crate dependency
boundaries (§2), and the invitation-token security semantics are all
unchanged.

### 1. InvitationToken serialization safety (§9.6)

**Issue:** `InvitationToken` derived `Serialize`/`Deserialize`
(`#[serde(transparent)]`), and `Command` (which embeds the token in
`JoinGame`) derived them too. Ordinary application-domain serialization
could therefore expose the join secret through JSON/DTO paths, despite
the redacted `Debug`.

**Changes:**

- `crates/chess-models/src/invitation.rs` — `InvitationToken` drops
  `Serialize`/`Deserialize` and `#[serde(transparent)]`. The inner value
  stays private; the redacted `Debug` is preserved; a redacted `Display`
  impl is added so `to_string()` cannot leak either. `as_str()` remains
  the only read path of the secret, used at the transport boundary.
- `crates/chess-models/src/command.rs` — `Command` drops its
  `Serialize`/`Deserialize` impls. Rationale: the transport is Protobuf
  (§4.2); JSON round-trip behavior of the command enum is not worth
  exposing the secret through application-domain serialization.
  `DrawRule` keeps Serde (no secret, §4.2 payload). Non-secret types
  (`GameSnapshot`, `GameError`, enums, IDs) keep Serde unchanged.
- `crates/chess-models/src/lib.rs` — crate docs document the serialization
  safety rule; the Protobuf wire contract is untouched (`JoinGame
  .invitation_token` is still a string field carrying the raw token over
  the intended authenticated transport). Conversions remain
  `game-server`'s job — no `chess-models` → `chess-protocol` dependency
  is introduced.
- **Tests** (`crates/chess-models/tests/serde.rs`): the
  transparent-token serialization test is replaced by security regression
  tests — redacted direct `Debug` and `Display`; redaction through
  derived `Debug` containers (`Command::JoinGame`); a compile-failure
  assertion that neither `InvitationToken` nor `Command` satisfies
  `Serialize`; a scan asserting the raw secret does not appear in Serde
  output of any domain object (snapshot, error, event); `DrawRule`
  keeps Serde. The eleven-command list test now asserts Debug redaction
  instead of JSON round-trips.

**Not changed (deferred, per review):** token issuance/verification/
hashing/persistence (P3-M2/P3-M3); the `CancelGame` inconsistency
(§5.1/§5.3 vs eleven commands); ack/event variants beyond the
owner-approved named set; deferred `GameSummary`/`GameRecord`/
`ConnectionId`; protocol-version negotiation implementation.

### 2. Build-script environment tracking (crates/chess-protocol/build.rs)

**Issue:** the build script emitted no rerun directives, so Cargo could
not track `PROTOC_REGENERATE`/`PROTOC` changes or the `.proto` source;
it also accepted any truthy `PROTOC_REGENERATE` value and ignored the
`protoc` exit status.

**Changes:**

- Emits `cargo:rerun-if-env-changed=PROTOC_REGENERATE` before reading the
  variable, `cargo:rerun-if-env-changed=PROTOC`, and
  `cargo:rerun-if-changed=proto/chess/v1/chess.proto`.
- Regenerates only when `PROTOC_REGENERATE` is exactly `"1"` (previously
  any set value).
- The `libprotoc 37.0` version requirement is unchanged; the
  `protoc --version` invocation now also checks the exit status.
- **Verified:** flipping `PROTOC_REGENERATE` on/off and changing
  `PROTOC` reruns the build script without `cargo clean`; a plain build
  with nothing changed does not rerun it; touching the proto reruns it;
  a wrong `PROTOC` binary fails with the version-check error; a no-`protoc`
  normal build succeeds against the committed generated code; the pinned
  regeneration remains diff-clean.

**Documents updated:**

- `crates/chess-models/src/lib.rs` — serialization-safety section.
- `docs/protobuf-build.md` — rerun-directive and exact-gate notes.
- `docs/architecture/review-notes.md` — this section.

**Round 23 complete. Stage 2.3 hardening only — P3-M2 is not started
and is not authorized by this round.**

## 28. P3-M1 hardening follow-up — effective compile-fail fixtures for the invitation-token rule (round 23.5)

**Date:** 2026-12-14. **Scope:** Stage 2.4 — test infrastructure only.
Round 23 replaced the vacuous `assert_not_serializable::<T>()` helper
with a *nominally* compile-failing test, but the helper still compiled
unconditionally, so the missing-`Serialize` guarantee was not actually
enforced at build time. Stage 2.4 makes the guarantee real. No production
source change (only crate docs in `lib.rs`), no Protobuf change, no ADR
revision change, no P3-M2.

### 1. trybuild compile-fail fixtures

**Changes:**

- Root `Cargo.toml` — `trybuild = "1.0.127"` added to
  `[workspace.dependencies]`.
- `crates/chess-models/Cargo.toml` — `trybuild` added to
  `[dev-dependencies]`; the dependency-boundary test's allow-list
  (`crates/chess-models/tests/dependency_boundary.rs`) becomes
  `{ serde_json, trybuild }` and the boundary test's header docs are
  updated to match.
- `crates/chess-models/tests/ui/invitation_token_not_serializable.rs`
  — calls `serde_json::to_string(&InvitationToken::new(...))`.
- `crates/chess-models/tests/ui/command_not_serializable.rs` — calls
  `serde_json::to_string(&Command::JoinGame { .. })`.
- `crates/chess-models/tests/ui/*.stderr` — the expected diagnostics,
  each `error[E0277]: the trait bound \`…: serde::Serialize\` is not
  satisfied` (required by the `serde_json::to_string` bound).
- `crates/chess-models/tests/serde.rs` — `assert_not_serializable` and
  its vacuous test are removed; `invitation_token_secret_is_only_
  reachable_through_as_str` asserts the runtime half (`as_str()`);
  `compile_fail_no_serialize_fixtures` runs
  `trybuild::TestCases::new().compile_fail("tests/ui/*.rs")`.

**How the guarantee is enforced:** trybuild fails the harness when a
fixture **compiles** (i.e. a `Serialize` impl regressed on either type)
or when it fails for any reason other than the exact expected diagnostic.
Both halves of §9.6 are therefore pinned: the redacted `Debug`/`Display`
by runtime tests, the missing `Serialize` by compile-time fixtures.

**Negative control (verification that the fixtures fail on the missing
bound, not on harness plumbing):** each fixture body was compiled outside
trybuild as a scratch crate against `chess-models` + `serde_json` 1.0.157.
Both fail with exactly `error[E0277]: the trait bound
\`InvitationToken: serde::Serialize\` is not satisfied` (resp.
`chess_models::Command: serde::Serialize`) — matching the committed
`.stderr` files. `cargo test -p chess-models --test serde` reports both
fixtures `ok`.

**Validation:** `cargo fmt --all --check` clean; `cargo test --workspace`
green (chess-models: 3 boundary + 14 serde tests, all passing);
`cargo clippy --workspace --all-targets` green apart from the two
pre-existing warnings (`chess-core/src/san.rs` `manual_contains`,
`packages/ui/src/echo.rs` redundant closure) and the seven reserved
unused-workspace-dependency warnings.

**Documents updated:**

- `crates/chess-models/src/lib.rs` — §9.6 doc bullet now points at the
  trybuild fixtures.
- `crates/chess-models/tests/dependency_boundary.rs` — dev-dependency
  allow-list and header docs.
- `docs/architecture/review-notes.md` — this section.

**Stage 2.4 complete. Test infrastructure for the §9.6 rule only —
P3-M2 is not started and is not authorized by this round.**

## 29. Stage 2.5 — Phase 3 architecture reconciliation: multiplayer.md rev. 5, roadmap rev. 5, §14A protocol proposals, bounded P3-M2 scope (round 24)

**Stage 2.5 scope (documentation only):** reconcile revision/authority
inconsistencies across the architecture documents ahead of P3-M2, resolve
five protocol design gaps as *proposals*, and bound the P3-M2
invitation-token scope. No application code, no `.proto` change, no
generated-code change, no behavior change; P3-M2 is neither started nor
authorized by this round.

**Files inspected:** `multiplayer.md` (rev. 4 working state), ADR-0003
(revs. 1–3), ADR-0005 (revs. 1–2), ADR-0006 (revs. 2–4), ADR-0009 (revs.
1–2), `implementation-roadmap.md` (revs. 3–4 working state),
`overview.md`, `platform-support.md`, this file (rounds 19–23.5), and the
read-only protocol reference `crates/chess-protocol/proto/chess/v1/
chess.proto` (11-command `ClientMessage`, 3-variant `CommandAck`,
single-variant `GameEvent`, `GameResult.CANCELLED`, `Version`,
`ConnectionReady`). Superseded ADR revisions were recovered from the
revision histories and git history rather than assumed from references.

**Conflicts found and resolved (C1–C11):** ADR-0006 header "Supersedes:
rev. 2" → revs. 2–3 (C1); ADR-0009 status conflating decision approval
with ADR approval → rewritten + Rev. 2 note (C2); ADR-0005 header rev. 4
vs Context rev. 3 → both rev. 5 + Rev. 2 note (C3); §14 #5 stale "both
still Proposed" blocks note → corrected to the round-21 approvals (C4);
roadmap P3-M2 "hash-only persistence" vs "no persistence" contradiction →
boundary *shape* now, durable store P3-M3 (C5); P3-M2 acceptance-criteria
gaps (expiry, wrong-game, failed-assignment, URL-safe, 256-bit, runtime
redaction audit, ticket separation, version check) → expanded (C6); P3-M1
"no CancelGame" note vs lifecycle cancellation → D-1 proposal +
conditional P3-M2 note (C7); protocol gaps (CancelGame, command acks,
game events, deferred types, version negotiation) → new multiplayer.md
**§14A** (C8); ADR-0006 rev. 3 history entry saying "Status remains
Proposed" next to a later approval bullet → Rev. 4 note (C9); ADR-0003
lines citing `multiplayer.md` rev. 4 → rev. 5 with Stage 2.5 notes, no
content change (C10); `overview.md` header/§1/§4 contract references →
rev. 5 with Stage 2.5 notes (C11). References inside revision-history and
approval entries that describe what a given revision *said* are
intentionally historical and were left unchanged; only current-state
references moved to rev. 5.

**Corrected authority map:** `multiplayer.md` **rev. 5** is the single
authoritative Phase 3 contract. Supporting: `overview.md` rev. 4,
`implementation-roadmap.md` **rev. 5**, `platform-support.md`,
`docs/protobuf-build.md`. ADR statuses: 0001 Proposed (P3-M4 gate) · 0002
Approved 2026-12-12 · 0003 rev. 3 **Approved 2026-12-14** (P3-M1 gate) ·
0004 Proposed · 0005 rev. 2 Proposed (P3-M3 gate) · 0006 rev. 4
**Approved 2026-12-14** (P3-M1 gate) · 0007 Approved 2026-12-12 · 0008
Proposed (P6 gate) · 0009 rev. 2 Proposed (P3-M2 gate). The seven
owner-approved §14 decisions (2026-12-14, round 19) remain recorded and
distinguishable from approval of the whole architecture or of ADR-0009;
nothing was marked approved that the owner had not approved.

**Protocol proposals (multiplayer.md §14A — all *proposed*; approving them
does not approve the document, any ADR, or P3-M2):**

- **D-1 `CancelGame`** — 12th mutating command
  (`{ game_id, command_id, expected_version }`); authorizer = either
  seated player; valid in `WaitingForPlayers`/`Ready`; ⇒ `Finished` with
  `result = cancelled`, version +1, `GameCancelled` event. Additive
  oneof variant ⇒ protocol minor bump 1.0 → 1.1 at P3-M2 if approved.
- **D-2 Command acks & events** — generic `CommandAccepted
  { command_id, version }` (existing three ack variants kept); additive
  `GameEvent` variants `GameCreated`, `GameJoined`, `GameStarted`,
  `GameCancelled`, `GameResigned`, `DrawOffered`,
  `DrawOfferCancelled`, `DrawOfferResponded`, `DrawClaimGranted`;
  `GameResultChanged` deliberately not proposed; events carry no
  invitation token.
- **D-3 Deferred types** — `GameSummary` → `chess-models` (P4 lobby);
  `GameRecord` → `chess-models` (P3-M3 read path); `ConnectionId` →
  `game-server` (transport/session). No wire change. ADR-0003 gains a
  rev. 4 only if the owner approves the ownership assignment.
- **D-4 Protocol-version negotiation** — pin major 1 / minor 0;
  per-frame check after upgrade-time authentication, before command
  processing; first-frame major mismatch ⇒ `Error(
  PROTOCOL_VERSION_UNSUPPORTED, major_mismatch)` + close; minor mismatch
  accepted with an informational log; no separate negotiation
  round-trip.
- **D-5 P3-M2 invitation-token scope** — ≥128-bit CSPRNG floor, 256
  recommended; URL-safe representation; `JoinGame` wire field stays
  `string`; hash-only *storage-boundary shape* enforced now (including
  the in-memory dev/test store), durable hash-only persistence P3-M3, no
  Redis; binding to `game_id` + seat/join op; single-use with atomic
  consumption together with successful seat assignment; concurrent joins
  ⇒ exactly one winner; failed validation or failed seat assignment does
  not consume a valid token; expiry = lifecycle-bound invalidation with
  no independent TTL; no plaintext exposure (P3-M1 trybuild + P3-M2
  runtime log/error/snapshot audit); never interchangeable with WS
  tickets; full test matrix (invalid / lifecycle-expired / replayed /
  wrong-game / wrong-seat / failed-assignment / concurrent-consumption);
  dev/test infrastructure only — no production-readiness promise.
  Status: *partially approved* — token existence and shape derive from
  §14 decision #5; the P3-M2 scope above is newly proposed.

**Documents changed:**

- `docs/architecture/multiplayer.md` → **rev. 5**: header/status; §1.1
  authority map; §1.3 note; §5.1 CancelGame footnote; §9.6 validity-window
  and persistence clarifications; §14 #5 blocks note; new **§14A**; §15
  rev. 5 history entry.
- `docs/architecture/implementation-roadmap.md` → **rev. 5**: header;
  contract references (§P1 draw-claim note, P1 protocol-level claim note,
  P3 blockquote, P5 note); P3-M1 completion note (D-3 ownership,
  CancelGame → D-1); P3-M2 scope/acceptance/exclusions rewritten per §14A
  (token scope, hash-only boundary shape vs P3-M3 durable persistence,
  version negotiation, conditional D-1/D-2, test matrix, no
  production-readiness promise); P3-M3 scope adds the durable
  `games.invitation_token_hash` boundary; cross-phase rules and
  revision-history row 5.
- `docs/architecture/decisions/0003-crate-layout.md` — header + three
  body references → `multiplayer.md` rev. 5 (Stage 2.5 notes; crate
  boundaries unchanged); Rev. 3 note (Stage 2.5) in revision history. No
  status change: **Approved at rev. 3**.
- `docs/architecture/decisions/0005-persistence.md` — header + Context
  → `multiplayer.md` rev. 5 (C3); Rev. 2 note (Stage 2.5). No status
  change: **Proposed** (P3-M3 gate).
- `docs/architecture/decisions/0006-protocol-and-auth.md` — header (revs.
  2–3 superseded; companion rev. 5); Context; Rev. 4 note (Stage 2.5). No
  status change: **Approved at rev. 4**.
- `docs/architecture/decisions/0009-auth-abstraction.md` — header (status
  split: decisions #1/#6 approved 2026-12-14, ADR revision itself not
  separately approved; companion rev. 5 + ADR-0006 rev. 4 approved); Rev.
  2 note (Stage 2.5). Status stays **Proposed** (P3-M2 gate).
- `docs/architecture/overview.md` — header status block; document-status
  convention item 1; §4 domain-model contract reference; §10 approval-
  status paragraph adds the Stage 2.5 reconciliation note.

**Security/architectural invariants verified against the reconciled
text:** tokens vs WS tickets are separate credentials (different purposes,
storage, validation paths, and wire fields); `GameId`/`PlayerId` remain
identifiers, not authorization secrets; authenticated `PlayerId` derives
only from a verified principal; tokens are single-use and
non-replayable (atomic consumption); seat assignment cannot race into
multiple successful joins (concurrent-join criterion); the in-memory
dev/test `SessionVerifier` cannot be silently selected in production
(production flag rejection, §9.3); `chess-models` stays independent of
`chess-core`/`chess-protocol`/transport/persistence/server;
`chess-protocol` owns the wire format (D-1/D-2 are additive proto
changes); the server-authoritative model is not weakened (D-4 checks the
frame version before command processing; tokens never appear in events or
snapshots).

**Approval-status discipline:** no ADR was marked approved, and neither
`multiplayer.md` nor the roadmap was promoted past Proposed, by this
stage. §14A entries are proposals; the only new *approvals* they record
are the historical round-21 ADR-0003 rev. 3 / ADR-0006 rev. 4 approvals
referenced by §14 #5's blocks note.

**Stage 2.5 complete. P3-M2 remains gated on ADR-0009 rev. 2 approval
plus owner decisions on §14A D-1…D-5.**

## 30. Stage 2.6 — Protocol contract consistency review: ack contract, event envelope, bearer token redemption + hashing, first-frame ordering (round 25)

**Stage 2.6 scope (documentation only):** correct the remaining
protocol-contract gaps found during independent review of commit
`05bc9ea` (Stage 2.5). Five areas were resolved *in place* in the
contract documents and the affected §14A proposals: (1) a uniform
acknowledgement contract for all mutating commands; (2) the `GameEvent`
envelope identity and versioning; (3) invitation-token redemption
semantics (bearer vs PlayerId-bound); (4) token generation/encoding/
hashing precision; (5) first-frame protocol-version validation
ordering. No application code, no `.proto` change, no generated-code
change, no manifest change, no behavior change; D-1…D-5 stay Proposed;
P3-M2 is neither started nor authorized by this round.

**Files inspected:** `multiplayer.md` (rev. 5 working state),
`implementation-roadmap.md` (rev. 5), `overview.md`,
`docs/protobuf-build.md`, `platform-support.md`, this file (rounds
19–24), ADR-0003/0005/0006/0009 headers and bodies, and the read-only
protocol reference `crates/chess-protocol/proto/chess/v1/chess.proto`
(11-command `ClientMessage`, 3-variant `CommandAck`, single-variant
`GameEvent { version, event }`, `Version`, `ConnectionReady`,
`Snapshot`, `Pong`).

**Inconsistencies found and resolved:**

- **Ack field inconsistency (D-2, §4.3/§4.4):** `MoveAccepted` carried
  `command_id` + `version`; `GameCreated` carried neither;
  `DrawClaimResult` carried neither. Seven mutating commands
  (`JoinGame`, `StartGame`, `OfferDraw`, `CancelDrawOffer`,
  `RespondDrawOffer`, `Resign`, and proposed `CancelGame`) had no ack
  variant at all. Resolved: every acknowledgement carries
  `command_id` + the post-transition authoritative `version`;
  `GameCreated` and `DrawClaimResult` gain both fields (payloads
  preserved); a generic `CommandAccepted { command_id, version }`
  variant covers the remaining commands. Accepted state-changing
  command ⇒ exactly one ack; rejected command ⇒ `Error` (§10), never an
  ack; non-mutating commands keep their non-ack responses (`RequestSync`
  ⇒ `Snapshot`, `Ping` ⇒ `Pong`). Idempotent replay of a command whose
  ack was already delivered returns the **stored ack byte-for-byte**
  (§8.2), never a second live execution. `ClaimDraw` is acked with the
  outcome (`DrawClaimResult`) whether granted or inadmissible —
  inadmissible is an *accepted* command whose result is a claim
  rejection, distinct from command-level `Error`.
- **Event identity/versioning (D-2, §4.2/§6.4):** the `GameEvent`
  envelope carried `version` while event payloads inconsistently
  carried `game_id`; `MoveApplied` duplicated `version` in its payload;
  subscriptions are keyed `(game_id, player_id)` with no
  single-game-per-connection restriction, so payload-level `game_id`
  would have to be mandatory everywhere. Resolved: identity and
  versioning live in the **outer `GameEvent { game_id, version,
  event }`** envelope; the `MoveApplied` payload `version` is reserved
  and not reused; payload variants carry actor/transition fields only
  (`GameCreated { creator_player_id, color }`, `GameJoined { player_id,
  color }`, `GameStarted` fieldless, `GameCancelled { cancelled_by }`,
  `GameResigned { resigned_by, result }`, `DrawOffered
  { offerer_player_id }`, `DrawOfferCancelled { offerer_player_id }`,
  `DrawOfferResponded { accepted }`, `DrawClaimGranted { rule }`); the
  envelope is assembled at the fan-out boundary, so contradictory
  version values are impossible by construction. `GameResultChanged`
  deliberately remains unproposed; the `GameCreated` event carries no
  invitation token (distinct from `CommandAck::GameCreated`). Additive
  change ⇒ protocol minor bump 1.0 → 1.1 at P3-M2.
- **Token redemption ambiguity (D-5, §9.6):** the §9.6 text mixed
  bearer-style possession semantics with D-5's "binding to seat/join
  op" phrasing, reading like a PlayerId-bound invitation even though
  the issuance flow never identifies the intended recipient.
  Resolved: **bearer model, bound to `game_id` + the remaining free
  seat**. Possession of the valid token authorizes an otherwise
  eligible authenticated, unseated player to claim the designated
  seat. Consequences: any invitee can use a shared token; the token
  cannot enforce *who* joins, only *that* the game admits a seat-holder.
  Wrong-seat behavior defined precisely: while the game is
  `WaitingForPlayers` with exactly one free seat, wrong-seat is not a
  distinct failure — the token simply claims the one free seat;
  already-seated player or full game ⇒ `SEAT_TAKEN`/`GAME_FULL`/
  `GAME_NOT_ACTIVE`; different game ⇒ `invalid_invitation` (no
  cross-game oracle); a failed seat assignment does not consume a valid
  token. The approved token **shape** (opaque string) is unchanged; no
  recipient field is added.
- **Token hashing/representation imprecision (D-5, §9.6):** generation,
  encoding, and digest rules were scattered or implicit. Resolved: 32
  random bytes (256 bits) from a CSPRNG (≥128-bit entropy floor);
  wire/URL form = URL-safe base64 without padding; stored form =
  SHA-256 over the **raw decoded token bytes** with fixed domain-
  separation prefix `"chess.invitation-token.v1"`; stored digest is the
  32-byte digest; the raw token is never persisted or logged. Rationale
  recorded: a slow password hash (argon2/bcrypt) is unnecessary because
  uniformly random 256-bit tokens have no exploitable low-entropy
  region to brute-force — an attacker must guess the full 256-bit value
  or obtain it, and hashing speed does not change that; the slow-hash
  defense targets user-chosen passwords, a different threat model.
  Boundary split kept: P3-M2 in-memory hash-only boundary, P3-M3
  durable hash-only persistence; no Redis, no new persistence
  mechanism.
- **First-frame ordering underspecified (D-4, §4.5):** D-4 described a
  "per-frame check after upgrade-time authentication, before command
  processing" but did not pin undecodable frames, absent versions, or
  frames arriving before `ConnectionReady`. Resolved as §4.5 **rules
  6–7**, an explicit sequence: (1) upgrade-time authentication first;
  (2) undecodable first frame ⇒ close, no `Error` response; (3) absent
  `protocol_version` ⇒ treated as major 0 ⇒ mismatch; (4) major
  mismatch ⇒ `Error(PROTOCOL_VERSION_UNSUPPORTED, major_mismatch)` +
  close, terminal; (5) major match + minor mismatch ⇒ accepted,
  informational skew log; (6) decodable + valid ⇒ normal processing.
  No application command executes before compatibility is validated.
  A valid application frame arriving **before** `ConnectionReady` is
  validated and processed normally (nothing is queued — the frame is
  not buffered behind readiness); `ConnectionReady` still precedes the
  ack on the wire, and the client contract (§6.6) forbids sending
  earlier. No separate negotiation round-trip is added.

**Updated documents (all with "(Stage 2.6: …)" notes; current-state
references moved to rev. 6, historical entries left as-is):**

- `docs/architecture/multiplayer.md` → **rev. 6**: header/status + date
  line; Rev. 6 history paragraph; §1.1 authority map (roadmap → rev. 6);
  §1.3; line 19 round history "(rounds 3–25)"; §4.2 (12 commands
  incl. proposed `CancelGame`; `GameEvent` envelope; ack/replay
  rules); §4.3 per-command ack table; §4.4 ack/event/move-record
  rewrite; §4.5 rules 6–7; §6.2 envelope-version wording; §6.4 fan-out;
  §9.6 bearer redemption + hashing contract; §14A D-2/D-4/D-5 rewritten
  in place (all stay Proposed / partially approved); §15 rev. 6
  history entry.
- `docs/architecture/implementation-roadmap.md` → **rev. 6**: header +
  authoritative-contract reference; P1 note, P1 protocol-level-claim
  note, P3 contract blockquote, P5 note, cross-phase owner-approval
  gate; P3-M1 gate note (Stage 2.6 in-place-update sentence); P3-M2
  scope rewritten (bearer redemption, token generation/encoding/
  hashing, ack-contract fields, envelope, §4.5 rules 6–7) and
  acceptance rewritten (new ack-contract tests, event-envelope tests,
  bearer wrong-seat matrix, expanded protocol-version cases; no
  production-readiness promise); revision-history row 6. Status stays
  **Proposed**.
- `docs/architecture/overview.md` — header companions (multiplayer rev.
  6 / roadmap rev. 6, "Stages 2.5 and 2.6"); §1 class-1 authority
  paragraph; §4 contract reference + `InvitationToken` domain-model row
  rewritten (bearer, hashing contract); §10 approval paragraph extended
  with the Stage 2.6 (round 25) summary.
- `docs/protobuf-build.md` — contract reference line → rev. 6 (tooling
  decision unchanged since rev. 5).
- `docs/architecture/decisions/0003-crate-layout.md` — header + Context
  + wiring rules → rev. 6 (Stage 2.6 notes); Rev. 3 note (Stage 2.6).
  No status change: **Approved at rev. 3**.
- `docs/architecture/decisions/0005-persistence.md` — header + Context
  → rev. 6; Rev. 2 note (Stage 2.6). No status change: **Proposed**
  (P3-M3 gate).
- `docs/architecture/decisions/0006-protocol-and-auth.md` — Companion +
  Context → rev. 6; Rev. 4 note (Stage 2.6): the ADR was **Approved at
  rev. 4**; Stage 2.6 ack-contract items are proposed D-2 amendments
  that would revise the ADR only with owner approval. No status change.
- `docs/architecture/decisions/0009-auth-abstraction.md` — Companion
  → rev. 6 (§14A "updated in place by Stage 2.6"); Rev. 2 note (Stage
  2.6). No status change: **Proposed** (P3-M2 gate).

**Security/architectural invariants verified against the updated
text:** every accepted state-changing command acks exactly once with
the authoritative version (client sync and replay use the same
contract); replayed commands never re-execute and never double-ack
(stored-ack rule); the envelope cannot carry a contradictory
`game_id`/`version` (single fan-out assembly point); event payloads
carry no invitation token and no version (tokens appear only in
`CommandAck::GameCreated`; versions only in envelopes); bearer tokens
authorize seat *eligibility*, not identity — authorization still flows
through the authenticated principal + seat state; failed seat
assignment does not burn a valid token (replay/consumption matrix);
hash-only storage boundary preserved across P3-M2/P3-M3 (raw bytes
exist only transiently in the request path); protocol-version
validation precedes command execution in every first-frame case
(undecodable, absent, major-mismatch, minor-mismatch, pre-ready);
`chess-protocol` wire changes for D-1/D-2 remain additive oneof
variants ⇒ minor bump 1.0 → 1.1, no `.proto` file touched by this
stage.

**Approval-status discipline:** no ADR was marked approved and neither
`multiplayer.md` nor the roadmap was promoted past Proposed. §14A
D-2/D-4/D-5 are updated proposals; D-1/D-3 are untouched. The D-2
ack/event refinements and the D-5 bearer/hashing refinements are new
*proposals* recorded in place — approving them requires explicit owner
decisions.

**Stage 2.6 complete. P3-M2 remains gated on ADR-0009 rev. 2 approval
plus owner decisions on §14A D-1…D-5 (D-2, D-4, D-5 as amended by
Stage 2.6).**

---

## 31. Stage 2.7 — CreateGame idempotency and remaining state-transition consistency: `create_requests` + encrypted recovery column, draw-decline transition, terminal-result delivery, bearer-wording reconciliation (round 26)

**Stage 2.7 scope (documentation only):** resolve the four remaining
consistency gaps found reviewing commit `8dd20ef` — (1) CreateGame
idempotency + invitation-token delivery/recovery, (2) draw-offer decline
semantics, (3) leftover recipient-bound token wording, (4) terminal move
result delivery — plus the §9.6 domain-separation wording correction and
stale cross-reference fixes. No production code, no `.proto` file, no
generated protocol code, no manifest changed; P3-M2 not started.

**Issue 1 — CreateGame idempotency and ack recovery (multiplayer.md
§8.8, new; §4.2/§4.3/§7.3/§7.4/§8.1/§8.2/§9.6/§10/§14A D-5/§14 #5
updated).** The §4.4 ack contract requires byte-for-byte replay, but
`CreateGame` generates its own `game_id`, so the per-game
`UNIQUE (game_id, player_id, command_id)` key cannot exist before
creation, `game_commands.game_id` is `NOT NULL REFERENCES games(id)`, and
the ack's plaintext `invitation_token` cannot be reconstructed from the
hash-only stored digest. **Chosen design (Option A):** a dedicated
`create_requests` record keyed by `UNIQUE (player_id, command_id)`
(`player_id` from the authenticated principal — never the payload —
storing the canonical `payload_hash` and the generated `game_id`), plus a
**recovery-only** `games.invitation_token_encrypted` column (AES-256-GCM
ciphertext under one server-managed data key held in server
configuration). Transaction sequence (§8.8): lookup by key → same hash ⇒
load the game row, decrypt, return the **stored** ack byte-for-byte
(original `game_id` + original token), COMMIT; different hash ⇒
`DUPLICATE_COMMAND`; no record ⇒ generate `game_id` + 32 CSPRNG bytes,
compute hash + digest + ciphertext in memory, INSERT `games` (hash +
ciphertext) + `game_players` + `create_requests` atomically, COMMIT, then
publish/ack ("durable before visible"). Concurrent identical creates
serialize on the `create_requests` UNIQUE constraint; the `23505` loser
follows the §8.4 rollback-and-replay recovery — exactly one game, one
token, ever. Restart recovery: the durable rows survive; the replay
returns the original ack. **Hash-only verification is untouched:** join
verification uses `invitation_token_hash` only; the ciphertext is
decrypted solely on the replay path, never logged, never in
snapshots/events; plaintext is never stored. **Alternatives evaluated
and rejected:** (B) token rotation/reissuance — breaks byte-for-byte
replay, contradicts "issued once", needs atomic invalidation of the old
token; (C) record-only (no token) — the retry gets a `game_id` with no
join secret or needs a wire variant; (D) plaintext column — violates the
§9.6 hash-only contract. **CreateGame is explicitly a special idempotency
path** distinct from ordinary per-game commands: key scope, no
`expected_version`, no game-row lock, ack `version` always the stored 0.
Operational trade-offs recorded: one new secret (the data key) to
provision/back up/rotate; losing it makes unreplayed create acks
unrecoverable (games + join verification unaffected); key rotation
(re-encrypt) deferred.

**Issue 2 — draw-decline semantics (multiplayer.md §4.3 ack table, §5.5
rule 9, §6.1).** The rev. 2–6 wording "declining ⇒ no state change beyond
the event" contradicted §6.1 (every accepted state-changing command
increments the version by exactly 1) and the §4.3 ack table's "offer
cleared". **Resolution:** a decline **clears `pending_draw_offer`** and
**increments the version by exactly 1** — an accepted state-changing
transition — publishes `DrawOfferResponded { accepted: false }`, acks with
`CommandAccepted { command_id, version }` carrying the post-decline
version, and the post-decline snapshot reports
`pending_draw_offer = null`. Idempotent retry of the same `command_id`
returns the stored ack without re-evaluation (a fresh decline would fail
`DRAW_OFFER_NOT_PENDING`). Accept behavior unchanged
(`Finished(draw)`, version +1). §6.1 now names "respond — accept and
decline alike" explicitly.

**Issue 3 — bearer-wording reconciliation (multiplayer.md §9.6).** The
rev. 5 clarification's clause "or the presenting player is not the one
being seated" described the pre-bearer recipient-bound model and
contradicted the rev. 6 bearer redemption block. It is now explicitly
marked **superseded**; token invalidity is exactly: unknown, consumed, or
game not `WaitingForPlayers`. All other documents were swept
(`grep -n "declin\|recipient\|not the one being seated\|bearer"`):
roadmap P3-M2/M3, overview §4, ADR-0009, and §14A D-5's test matrix
already use bearer-correct wording ("unseated non-recipient presenter");
no other residue found.

**Issue 4 — terminal move result delivery (multiplayer.md §4.4 new
normative rule, §6.2 client contract, §6.4 fan-out).** `MoveApplied`
carries no result and the old "read from the subsequent snapshot" wording
never said when a snapshot arrives. **Chosen design:** when a move's
transaction commits with a terminal `result` (checkmate, stalemate,
automatic fivefold, automatic 75-move, automatic dead position), the
server publishes the `MoveApplied` event **and then an authoritative
`Snapshot` at the same version N** to every subscription, in that order;
no extra version increment; the snapshot is a read of the committed
state. **Client rule:** never finalize a result from local inference —
the pushed snapshot is the sole authoritative source of `result`; a
missed snapshot converges via the §6.2 resync path. Non-terminal moves
push no snapshot. **Rejected alternative:** an optional terminal `result`
field on `MoveApplied`/`MoveAccepted` — duplicates authoritative data,
creates a second definition point, and adds wire fields for a delivery
concern. No `.proto` change: the contract rides existing `Snapshot` /
`GameEvent` shapes.

**Issue 5 — domain-separation wording (multiplayer.md §9.6).** The
claim that the `"chess.invitation-token.v1"` prefix means a token digest
"can never collide with" another secret's digest was corrected: the
prefix provides **cross-domain-confusion resistance** (a prefixed digest
cannot be mistaken for or replayed as an unprefixed digest of another
secret; the fixed prefix prevents concatenation-collision tricks), while
**collision resistance remains a SHA-256 property** (~2¹²⁸ birthday work
— ample here). Generation, encoding, and digest contracts unchanged.

**Stale cross-references fixed:** `§8.2 steps 3, 6` → `§8.2 steps 3, 5`
(the post-lock re-lookup is step 5) in §8.1, §10 (`DUPLICATE_COMMAND`
row, retryable classification) — three occurrences; §14A D-2's "steps 2,
5" and §9.4's "step 6" (membership check) were already correct.

**Documents updated (all with "(Stage 2.7: …)" notes; current-state
references moved to rev. 7; historical entries untouched):**

- `docs/architecture/multiplayer.md` → **rev. 7**: header + rev. 7
  paragraph; §1.1 authority map (roadmap → rev. 7); §1.3; §4.2 rules
  (CreateGame special path + replayable ack); §4.3 operation + ack tables
  (CreateGame §8.8 note; decline row); §4.4 ack contract + `MoveApplied`
  row + new **terminal move result delivery** rule; §5.5 rule 9 rewrite;
  §6.1 (respond = accept + decline; CreateGame starts the counter); §6.2
  client contract; §6.4 fan-out; §7.3 schema (`create_requests`,
  `invitation_token_hash` + `invitation_token_encrypted`, recovery-only
  notes) + §7.4 invariant row; §8.1 (key scopes + step-ref fix); §8.2
  (CreateGame exception pointer); **new §8.8**; §9.6 (issuance recovery
  pointer, domain-separation correction, rev. 5 bearer residue marked
  superseded, storage-boundary + persistence amendments); §10 (step-ref
  fixes); §14 #5 consequences; §14A D-5 amended in place (recovery
  column) — still proposed; §15 rev. 7 entry.
- `docs/architecture/implementation-roadmap.md` → **rev. 7**: header +
  authoritative-contract reference; P3-M2 scope (draw-decline transition,
  CreateGame idempotency) + acceptance (CreateGame idempotency tests,
  draw-decline test, terminal-move delivery tests); P3-M3 scope
  (`create_requests`, hash + encrypted columns, ack recovery) +
  acceptance (create-replay recovery incl. after restart); cross-phase
  owner-approval gate (rev. 7; Stage 2.7 D-5 note); revision-history row
  7. Status stays **Proposed**.
- `docs/architecture/overview.md` — header companions (rev. 7, "Stages
  2.5, 2.6, and 2.7"); §1 class-1 authority paragraph; §4 contract
  reference + `InvitationToken` row (recovery column); §10 approval
  paragraph extended with the Stage 2.7 (round 26) summary.
- `docs/protobuf-build.md` — contract reference line → rev. 7 (tooling
  decision unchanged since rev. 5).
- `docs/architecture/decisions/0003-crate-layout.md` — header + Context
  + wiring rules → rev. 7; Rev. 3 note (Stage 2.7: §8.8 lands inside
  `game-server` + adapters; crate boundaries unchanged). No status
  change: **Approved at rev. 3**.
- `docs/architecture/decisions/0005-persistence.md` — header + Context
  → rev. 7; Rev. 2 note (Stage 2.7: §7.3/§7.4/§8.8 extend the durable-
  store scope — `create_requests`, hash + encrypted columns, fold-in at
  the ADR's next revision if approved). No status change: **Proposed**
  (P3-M3 gate).
- `docs/architecture/decisions/0006-protocol-and-auth.md` — Companion +
  Context → rev. 7; Rev. 4 note (Stage 2.7: §8.8 and the terminal
  snapshot are server-side with **no wire-format change**; the decline
  transition reuses existing shapes). No status change: **Approved at
  rev. 4**.
- `docs/architecture/decisions/0009-auth-abstraction.md` — Companion →
  rev. 7 (§14A "updated in place by Stages 2.6/2.7"); Rev. 2 note
  (Stage 2.7: principal-derived `player_id` keying reinforces the
  identity rule). No status change: **Proposed** (P3-M2 gate).

**Security/architectural invariants verified against the updated
text:** raw invitation tokens are never stored in plaintext (hash for
verification; ciphertext under an out-of-band key for recovery only, and
the ciphertext is not a plaintext store); a token is issued **exactly
once** per game — replays return stored bytes, never new issuances; the
`create_requests` key is principal-derived (§9.4 — identity never from
the payload); concurrent creates cannot produce two games or two tokens
(UNIQUE constraint + §8.4 recovery); version monotonicity is intact —
decline increments by exactly 1 like every accepted transition, and the
terminal snapshot introduces **no** version; the authoritative `result`
has exactly one source (the snapshot), so client and server cannot infer
different outcomes; "durable before visible" holds for the create path
(ack after COMMIT); the hash-only verification contract and the §9.2/
§9.6 separation are unchanged.

**Approval-status discipline:** no ADR was marked approved and neither
`multiplayer.md` nor the roadmap was promoted past Proposed. §14A D-5 is
amended in place (recovery column) and stays proposed/partially approved;
D-1/D-2/D-3/D-4 untouched. The §8.8 design, the decline transition, and
the terminal-delivery rule are recorded as contract text — the §8.8
storage additions become binding at P3-M2/P3-M3 only through the
milestone gates.

**Stage 2.7 complete. P3-M2 remains gated on ADR-0009 rev. 2 approval
plus owner decisions on §14A D-1…D-5 (D-2, D-4, D-5 as amended by
Stages 2.6/2.7).**

## 32. Stage 2.8 — Invitation-recovery cryptography and idempotency-contract finalization: AES-256-GCM envelope + key lifecycle, BYTEA digest representation, semantic-replay contract (round 27)

**Scope:** documentation-only resolution of three precision issues left
by the independent review of commit `8dd20ef`/`7d81a69` (Stage 2.7):
(1) the AES-256-GCM encrypted token storage format was named but not
specified; (2) the fixed 32-byte digest contract was not reconciled with
the `invitation_token_hash TEXT` schema sketch; (3) the "byte-for-byte"
CreateGame ack-replay wording was imprecise — the design stores the
`game_id` + encrypted token and *reconstructs* the ack, and the outer
`ServerMessage.request_id` differs per request anyway. No production
code, `.proto`, generated code, or manifest changed.

**Issue 1 — encryption envelope (multiplayer.md §8.8, normative):**
`games.invitation_token_encrypted` is a single 61-byte `BYTEA` envelope:
`key_version (1 byte) || nonce (12 bytes = 96 bits, fresh per encryption
from a CSPRNG, never reused under the same key) || ciphertext (32 bytes,
AES-256-GCM stream output over the raw token) || tag (16 bytes = 128-bit
GCM authentication tag)`. AAD binds the ciphertext to stable metadata —
UTF-8 `game_id ‖ 0x1F ‖ creator_player_id ‖ 0x1F ‖ command_id ‖ 0x1F ‖
key_version_byte` — reconstructed at decryption from the `games`/
`game_players`/`create_requests` rows, never stored in the envelope, so
tag verification also detects metadata substitution. The 1-byte key
version is the key identifier; the initial release has one key (0x01) and
rotation becomes re-encryption + version bump, not a schema change.

**Key lifecycle (normative):** externally provisioned through server
configuration or a secret-management facility; the same key must remain
available across restarts; the server never silently generates a
replacement key at startup; missing/invalid key configuration with durable
recovery enabled fails closed (P3-M2 in-memory needs no key — the
requirement attaches with P3-M3); the key is never in the application
database or logs; backup/recovery is an operator responsibility recorded
at P3-M3 deployment; rotation deferred but envelope-ready. The honest
boundary is stated explicitly: AES-GCM protects at rest against a
database-only leak but does **not** protect against compromise of both
the database and the configured key; deployment context is single-instance
at the P3-M2/P3-M3 boundary.

**Issue 2 — digest representation (multiplayer.md §7.3/§9.6, normative):**
`invitation_token_hash` is PostgreSQL `BYTEA NOT NULL CHECK
(octet_length(...) = 32)` — the raw SHA-256 output at rest, no textual
encoding; the in-memory dev/test store keeps the same raw 32-byte value.
The raw-token verification procedure is now stated explicitly in §9.6:
decode URL-safe base64 without padding → reject anything that is not
exactly 32 decoded bytes with the same `invalid_invitation` error (no
oracle) → SHA-256 over the `"chess.invitation-token.v1"` prefix + raw
bytes → fixed-size constant-time comparison against the stored digest →
raw token never stored, logged, or echoed. The generation/encoding/digest
contract itself is unchanged.

**Issue 3 — replay terminology (multiplayer.md §4.2/§4.3/§4.4/§8.8/§9.6/
§14A D-5):** the rev. 7 "byte-for-byte" wording is **replaced by the
semantic replay contract**: a same-`(player_id, command_id)` + same-payload
retry returns an ack with identical `command_id`, `version = 0`,
`game_id`, and `invitation_token` *value* (the original token, recovered
by decryption — never regenerated or rotated); identical serialized
Protobuf bytes are neither required nor guaranteed; the outer
`request_id` reflects the **current** request (§4.1). Same-payload /
different-payload idempotency behavior is unchanged (replay vs
`DUPLICATE_COMMAND`). **Wire-byte replay was evaluated and rejected**
(§8.8 alternative 4): storing the serialized ack would store the plaintext
token a second time (or duplicate the encryption layer), and Protobuf
serialization is not byte-stable across builds. All remaining
"byte-for-byte" occurrences in the docs are the file-corruption retention
policy (§7.7/§10.4 — unrelated) or historical revision-history text.

**Cross-document updates:** multiplayer.md → **rev. 8** (header, rev. 8
summary paragraph, §4.2/§4.3/§4.4, §7.3 schema + description, §8.8
envelope + key lifecycle + acknowledgement behavior + alternative 4, §9.6
representation + verification procedure + persistence, §14A D-5 wording,
§15 history); implementation-roadmap.md → **rev. 8** (header, P3-M2
scope/acceptance, P3-M3 scope/acceptance incl. the new encryption-envelope
test item, cross-phase gate, history row 8); ADR-0005 reference-only
update (header + Context → rev. 8, new Rev. 2 note (Stage 2.8) recording
the pinned representations; status unchanged **Proposed**).

**Invariants verified against the updated text:** the hash-only
verification contract is unchanged (BYTEA digest, constant-time compare);
plaintext is never stored (envelope is ciphertext under an out-of-band
key; AAD carries no secret); a token is issued exactly once (replays
reconstruct, never re-issue); nonce uniqueness is guaranteed by fresh
CSPRNG per encryption; key compromise alone or database compromise alone
does not expose tokens — only both together do (stated, not oversold);
fail-closed key handling prevents silent undecryptable-state creation;
milestone boundaries unchanged — **P3-M2 stays in-memory** (no key
required), **P3-M3 owns durable encrypted-token recovery and the
PostgreSQL schema**.

**Approval-status discipline:** no status changed. §14A D-1…D-5 and
ADR-0009 remain in their existing states (proposed/partially approved);
multiplayer.md and the roadmap remain **Proposed — pending owner
approval**; no implementation authorized.

**Stage 2.8 complete. P3-M2 remains gated on ADR-0009 rev. 2 approval
plus owner decisions on §14A D-1…D-5; the §8.8 envelope/key-lifecycle
contract becomes binding at P3-M2/P3-M3 only through the milestone
gates.**

---

## 33. Stage 2.9 — CreateGame recovery identity and retention consistency: AAD creator-identity reconstruction, ciphertext/idempotency retention coordination, notation + reference fixes (round 28)

**Scope:** documentation-only resolution of three inconsistencies found
within multiplayer.md rev. 8 / roadmap rev. 8: (1) the §8.8 AAD
reconstruction wording sourced the creator identity from the
`game_players` creator seat, but the `game_players` schema carries no
creator marker — after both seats are occupied the creator cannot be
reliably identified from that table; (2) §7.3 allowed nulling
`invitation_token_encrypted` once the game left `WaitingForPlayers`
while §8.8 promises semantic replay for same-payload `CreateGame`
retries — the two retentions were not coordinated; (3) the roadmap
header used `BYTEA(32)` (not valid PostgreSQL type notation) and several
live references still pointed at rev. 7. No production code, `.proto`,
generated code, or manifest changed; both contract documents remain at
**rev. 8** (Stage 2.9 amendments recorded within the rev. 8 history
entries).

**Issue 1 — AAD creator identity (multiplayer.md §8.8, normative):**
the AAD's `creator_player_id` is reconstructed from the **matched
`create_requests` row's `player_id`** — the authenticated principal
recorded at creation time — never from `game_players`. Fail-closed
consistency checks before decryption: `create_requests.game_id` = the
decrypted row's `games.id`; the matched row's `command_id` is the
replayed request's idempotency key; `create_requests.player_id` matches
a `game_players` membership for the referenced game; the envelope has the
exact 61-byte layout with a provisioned key-version byte. Any missing or
inconsistent metadata ⇒ recovery error, never re-issuance. The
reconstructed AAD must be **byte-for-byte identical** to the
encryption-time AAD (field order, canonical UUID form, `0x1F`
separators, key-version byte). No creator marker or new column added.

**Issue 2 — retention coordination (multiplayer.md §7.3/§7.8/§8.8,
roadmap P3-M3 scope/acceptance):** `invitation_token_encrypted` is
retained **at least as long as the corresponding `create_requests`
idempotency record** and is **never nulled while semantic `CreateGame`
replay is still promised** — nulling it while the idempotency row remains
would make the promised replay unrecoverable. Initial-release policy
unchanged (retain for the life of the record; finished games retained
indefinitely, decision #3); any future bounded-retention policy must
expire the `create_requests` record, the encrypted recovery material, and
the replay guarantee **together**. Token **redemption** validity (§9.6
lifecycle-bound) is kept explicitly **distinct** from
acknowledgement-recovery retention: lifecycle invalidation does not
expire the idempotency record or the ciphertext. The rev. 8 §7.3 "may be
nulled after `WaitingForPlayers`" sentence is replaced.

**Issue 3 — notation + references:** roadmap header `BYTEA(32)` replaced
by the normative §7.3 DDL reference (`BYTEA NOT NULL CHECK
(octet_length(invitation_token_hash) = 32)`); stale **live** rev. 7
references updated to rev. 8 (multiplayer.md §1.1 authority map,
overview.md header/status/§4, roadmap P5 note updated from rev. 6);
historical revision-history and superseded-stage references preserved
unchanged. Authority map ↔ roadmap now point to each other's current
revisions (both rev. 8) consistently.

**Cross-document updates:** multiplayer.md (Stage 2.9 amendments within
rev. 8 — header, §1.1, §7.3, §7.8, §8.8 AAD bullet + new reconstruction
bullet + retention paragraph, §15 history note); implementation-roadmap.md
(rev. 8 header, P3-M3 scope + acceptance, P5 note, history row 8 note);
overview.md (live rev. 7 → rev. 8 references; Stage 2.8/2.9 recorded in
the §10 approval-status paragraph).

**Approval-status discipline:** no status changed. §14A D-1…D-5,
ADR-0009, and both contract documents remain **Proposed — pending owner
approval**; no implementation authorized; P3-M2 not started.

**Stage 2.9 complete. Remaining owner decisions unchanged (§14A
D-1…D-5 + ADR-0009); awaiting owner review before any milestone.**

---

## 34. P3-M2 gate — owner approval of ADR-0009 rev. 2 and §14A D-1/D-2/D-4/D-5 (round 29)

**Scope:** owner approval recorded for the P3-M2 architecture-decision gate
and the four outstanding §14A protocol decisions, then **P3-M2
implementation** (application foundation / `game-server`, in-memory). This
round records the approvals first; the implementation itself is recorded in
the following round.

**Approved (2026-12-15, commit ref `0a3ddab`):**

- **ADR-0009 rev. 2** — the `SessionVerifier`/`AuthProvider` abstraction,
  upgrade-time binding, and in-memory dev/test implementation are approved
  as written. The P3-M2 architecture-decision gate is **closed**. ADR-0009
  status: Proposed → **Approved** (rev. 2; no technical content changed, no
  revision bump).
- **§14A D-1 — `CancelGame` command** — the twelfth mutating command
  (`CancelGame { game_id, command_id, expected_version }`) is approved.
  Authorization: either seated player; lifecycle-valid only while
  `WaitingForPlayers` or `Ready`; success transitions the game to `Finished`
  with `result = cancelled`, version increments by one, and a `GameCancelled`
  event is published.
- **§14A D-2 — command acknowledgements and game-event completeness** —
  the generic `CommandAccepted { command_id, version }` ack variant and the
  lifecycle/state `GameEvent` variants are approved, together with the
  Stage 2.6 ack-contract fields (every ack carries `command_id` +
  post-transition `version`; `GameCreated`/`DrawClaimResult` gain both
  fields; `MoveApplied`'s payload `version` is reserved; `game_id` +
  `version` live only in the outer `GameEvent` envelope).
- **§14A D-4 — protocol-version negotiation** — pin major 1 / minor 0,
  per-frame check after upgrade authentication and before any command
  processing; undecodable first frame ⇒ close with no `Error`; absent
  version ⇒ major 0; `PROTOCOL_VERSION_UNSUPPORTED` + close on major
  mismatch; minor mismatch accepted with an informational log.
- **§14A D-5 — P3-M2 invitation-token scope** — bearer binding (game +
  free seat), SHA-256 hashing contract (32 random bytes / 256 bits, URL-safe
  base64 without padding, domain-separation prefix
  `"chess.invitation-token.v1"`, constant-time compare, hash-only storage),
  atomic consumption with successful seat assignment, lifecycle-bound
  expiry (no independent TTL), no plaintext exposure, and the full test
  matrix are approved.

**Remain proposed:** **§14A D-3** (deferred domain types `GameSummary`,
`GameRecord`, `ConnectionId`) — not part of the P3-M2 gate; unchanged.

**Not approved (scope discipline):** ADR-0001, ADR-0004, ADR-0005, and
ADR-0008 are **not** approved by this round; the approval is limited to
ADR-0009 rev. 2 and §14A D-1/D-2/D-4/D-5. Approving these does not approve
multiplayer.md or any ADR as a whole.

**Cross-document updates:** multiplayer.md (§14A header + D-1/D-2/D-4/D-5
approval statuses); ADR-0009 (status → Approved rev. 2 + revision-history
note); implementation-roadmap.md (P3-M2 dependencies line + command-surface
wording).

**Round 29 complete. P3-M2 gate closed; implementation proceeds in the
following round.**

## 35. P3-M2 implementation — application foundation (`crates/game-server`, in-memory) (round 30)

**Scope:** the P3-M2 milestone (`implementation-roadmap.md`,
`### P3-M2`) against the round-29 gate (`## 34.`; ADR-0009 rev. 2 + §14A
D-1/D-2/D-4/D-5, approved 2026-12-15, commit ref `0a3ddab`). In-rev
implementation record — no revision bumps, no multiplayer.md changes.
D-3 remains proposed; ADR-0001/0004/0005/0008 remain unapproved and
untouched.

### Landed

**New crate `crates/game-server`** (modules: `conv`, `error`, `security`,
`session`, `time`, `version`, `registry`, `tokens`):

- **`GameRegistry`** applying the §8.2 pipeline in the normative order:
  idempotency lookup → per-game keyed-mutex lock → post-lock idempotency
  re-lookup → membership → lifecycle → turn/legality/app-state →
  `expected_version` → transition → commit → publish after commit. The
  §8.2 step-4 serialization point is the per-game keyed mutex (the
  §8.6/§8.7 process-local mechanism); the lock order is always game lock →
  registry mutex. No SQL, no durable persistence (P3-M3).
- **Version bookkeeping (§6.1):** `CreateGame` → 0; `JoinGame` 0 → 1;
  `StartGame` 1 → 2; move *k* uses `expected_version = 2 + i` and lands at
  `2 + k`; exact-equality check (`STALE_VERSION` carries
  `current_version`, classification `RequiresSync`); the Fool's-mate
  scenario ends at version 6.
- **D-5 invitation tokens (§9.6):** 32-byte CSPRNG issuance on
  `CreateGame`, URL-safe base64 without padding; SHA-256 over the raw
  decoded bytes under the domain-separation prefix
  `"chess.invitation-token.v1"` (the hash-only storage-boundary shape);
  verification + single-use consumption on `JoinGame`, atomic with
  successful seat assignment; failed validation or failed seat assignment
  does not consume a valid token; the raw value never leaves the
  `GameCreated` ack (wire-audited by
  `invitation_token_only_leaks_in_the_game_created_ack`).
- **D-4 version negotiation (§4.5 rules 6–7):** major 1 pin
  (`PROTOCOL_MAJOR = 1`); `PROTOCOL_MINOR = 1` after the additive D-1/D-2
  bump; minor skew accepted; major mismatch ⇒
  `PROTOCOL_VERSION_UNSUPPORTED` + close before any command processing;
  absent version ⇒ major 0; undecodable first frame ⇒ close with no
  `Error`.
- **D-1 `CancelGame`:** the twelfth mutating command; either seated
  player; lifecycle-valid while `WaitingForPlayers`/`Ready`; success
  transitions to `Finished` with `result = cancelled`, version +1, and
  `GameCancelled` published.
- **D-2 ack/event surface:** the `CommandAccepted` ack variant and the ten
  lifecycle/state `GameEvent` variants (`MoveApplied`, `GameCreated`,
  `GameJoined`, `GameStarted`, `GameCancelled`, `GameResigned`,
  `DrawOffered`, `DrawOfferCancelled`, `DrawOfferResponded`,
  `DrawClaimGranted`); every ack carries `command_id` + post-transition
  `version`; terminal moves publish `MoveApplied` followed by an
  authoritative `Snapshot` at the same version; creation (version 0)
  publishes events only.
- **ADR-0009 auth:** the `SessionVerifier` abstraction with upgrade-time
  identity binding (`upgrade_binds_the_principal_identity`); the
  in-memory seeded-player implementation lives behind the `dev-auth`
  Cargo feature and is never compiled into production builds (real
  provider is P5, owner decision #1).
- **§10 error taxonomy:** all fourteen `ErrorCode` variants mapped to wire
  error shapes with subcodes and classifications; `ClaimDraw`
  inadmissible ⇒ `DrawClaimResult` ack (a processed command, not an
  `Error`).
- **CreateGame idempotency (§8.8):** in-memory `create_requests` map
  keyed by `(player_id, command_id)`; a same-command retry replays a
  semantically identical `GameCreated` ack (original `game_id` + original
  token value, no re-issuance); a different payload ⇒
  `DUPLICATE_COMMAND`; concurrent identical creates serialize on the key
  and the loser replays the stored ack.

**Protocol/model surface (additive, minor 0 → 1):** `chess.proto` gains
`CancelGame`, `CommandAccepted`, and the lifecycle `GameEvent` variants;
`chess-models` gains `Command::CancelGame`, the ten-variant `GameEvent`,
and `GameEventEnvelope`; the generated code was regenerated with the
pinned protoc 37.0 and committed (regeneration is idempotent against the
committed tree); the compatibility and round-trip tests were updated for
the 1.0 → 1.1 additive bump.

### Acceptance matrix (roadmap P3-M2)

- Command-pipeline rejection matrix (membership/lifecycle/turn/version/
  idempotency): `tests/errors.rs` (8 tests), `tests/lifecycle.rs` (9),
  `tests/idempotency_concurrency.rs` (5).
- Draw-offer transitions incl. decline-clears-offer +1 (§5.5 rule 9),
  claim granted/inadmissible + automatic draws (§5.6), and both the
  resignation and checkmate terminal paths: `tests/lifecycle.rs`.
- Ack contract (§4.4): exactly one ack per accepted command with
  `command_id` + post-transition `version`; stored-ack replay; terminal
  `Snapshot` at the same version: `tests/protocol.rs`,
  `tests/idempotency_concurrency.rs`.
- Invitation-token matrix (§9.6): unknown/invalid, lifecycle-expired,
  replayed, wrong-game, wrong-seat (bearer semantics), failed-assignment
  non-consumption, concurrent-consumption, and no raw-token leakage:
  `tests/protocol.rs`, `tests/idempotency_concurrency.rs`.
- Protocol-version check (§4.5): undecodable first frame ⇒ silent close,
  absent version ⇒ major 0, first-frame major mismatch terminal, minor
  skew accepted, pre-`ConnectionReady` frame processed normally:
  `tests/protocol.rs`.
- `dev-auth` verifier gating: `dev_verifier_gates_on_seeded_credentials`
  (feature-gated).

### Quality gates

- `cargo fmt --all --check` — clean.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` —
  zero warnings (including the `dev-auth` feature path).
- `cargo test --workspace` — all suites green (default features, the CI
  Test-job invocation).
- `cargo test -p game-server --features dev-auth` — green (lib 18,
  errors 8, idempotency/concurrency 5, lifecycle 9, protocol 13).
- The committed generated protobuf code matches the pinned protoc 37.0
  output (regeneration produces no diff).
- Environment note: `cargo test --workspace --all-features` cannot *link*
  the Dioxus `desktop`/`web`/`mobile`/`api`/`ui` test binaries in this
  development environment — the `desktop`/`web` features pull in
  `dioxus-desktop` → `global-hotkey` → `libxdo-sys`, and the system
  library `libxdo` is not installed here. This is a pre-existing
  environmental limitation unrelated to this milestone (no `packages/*`
  changes; the CI Test job runs `cargo test --workspace`, and the CI
  Clippy job's `--all-features` invocation does not link).

### Out-of-scope changes required by the clippy gate (rust 1.100 / clippy 0.1.100)

Minimal, behavior-preserving lint fixes to previously committed code that
the `-D warnings` gate flags under the newer toolchain:

- `crates/chess-core/src/san.rs` — `head_body.iter().any(|c| *c == 'x')`
  → `head_body.contains(&'x')` (`clippy::manual_contains`).
- `packages/ui/src/echo.rs` — `use_signal(|| String::new())` →
  `use_signal(String::new)` (`clippy::redundant_closure`).
- `crates/game-server/src/conv.rs` — single-byte-array SHA-256 updates
  (`hasher.update([b'c'])` style) → `hasher.update(*b"c")`
  (`clippy::byte_char_slices`); byte-identical, so the canonical
  `payload_hash` encoding is unchanged.
- `crates/game-server/src/security/dev.rs` — the `dev-auth`-gated module
  had never been compiled before the gate run; its latent `Future`/`Ready`
  import was corrected and the `AuthMethod` import scoped to the test
  module.
- `crates/game-server/tests/errors.rs` — an `ErrorCase` type alias for the
  error-matrix tuple (`clippy::type_complexity`).

Cargo's unused-workspace-dependency notices for `axum`, `tokio`, `tower`,
and `game-server` in the root manifest are cargo notices, not clippy
lints; the dependencies are consumed by later milestones (P3-M3/M4) and
were left as-is.

### Interpretations recorded for owner review

- **(a)** `sha2`, `rand`, and `base64` are not in the multiplayer.md §2
  allow-list; they are required by the approved §9.6 token contract
  (CSPRNG bytes, SHA-256, URL-safe base64) and are used only inside
  `game-server` (server-side), never in the shared models. Added as
  workspace dependencies.
- **(b)** `UpgradeRequest`/`AuthError` are minimal projections of the §9.2
  upgrade handshake; the full §9.2 surface is deferred.
- **(c)** `AuthProvider` (the real provider) is deferred to P5 per §9.5 /
  owner decision #1; only the `SessionVerifier` abstraction + the
  in-memory dev/test implementation land here.
- **(d)** `DrawClaimResult.reason` is a free-form string carried in the
  ack (a processed command, not an `Error`).
- **(e)** The `GAME_NOT_ACTIVE/cancelled` subcode is defined in the §10
  taxonomy but is not emitted by the P3-M2 pipeline (`not_started` /
  `already_finished` / `None` are used instead); it is reserved for later
  milestones.
- **(f)** `initial_fen` is derived from `ChessGame::new().to_fen()` rather
  than a hardcoded string.
- **(g)** The snapshot's `claimable_draws` is populated only while the
  game is `Active`.
- **(h)** The roadmap's "in-memory repository implementation for tests" is
  satisfied by the registry's state maps; a separate `GameRepository`
  trait lands in P3-M3.
- **(i)** The roadmap's "per-game session task" is implemented as the
  per-game keyed-mutex critical section; there is no per-connection OS
  task at this milestone (transport is P3-M4).
- **(j)** Per-connection fan-out is deferred to P3-M4; the publisher
  records events/snapshots for tests.
- **(k)** A presenter whose token names a seat they already hold receives
  `SEAT_TAKEN`/`same_player_both_seats` (bearer semantics, §9.6).
- **(l)** The §4.5 minor-skew informational log is deferred to P3-M4 (no
  logging infrastructure at this milestone); the accept decision itself is
  implemented and tested.
- **(m)** The canonical `payload_hash` encoding (tag bytes + field order)
  is an internal idempotency detail; wire payloads are not hashed.
- **(n)** CreateGame semantic replay is served from an in-memory response
  cache holding the original token for replay; the encrypted recovery
  column lands in P3-M3.
- **(o)** Under the implemented §8.2 check order, `GAME_FULL` is
  unreachable on the `JoinGame` path (the seat rules take precedence); the
  variant remains in the taxonomy.
- **(p)** A `Snapshot` is published iff the post-transition lifecycle is
  `Finished` (terminal delivery, §4.4/§6.2).
- **(q)** In `OfferDraw`, the pending-offer check
  (`DRAW_OFFER_NOT_PENDING`) runs before the `expected_version` check.
- **(r)** `PendingDrawOffer.created_at_version` records the version at
  offer time (pre-increment).
- **(s)** `ILLEGAL_MOVE/game_already_over` is intentionally unreachable
  through the pipeline (the lifecycle check fires first); the subcode is
  kept for taxonomy completeness.
- **(t)** `RequestSync.since_version` is ignored in P3-M2 (a full snapshot
  is returned); delta/resume semantics are deferred.
- **(u)** `ConnectionSession::push` is `pub(crate)`, so integration tests
  cannot queue a `ConnectionReady` frame ahead of the first command; the
  `ConnectionReady` wire shape is covered by a direct conversion
  assertion (`connection_ready_wire_shape`) instead.
- **(v)** The `dev-auth` feature gate guarantees the in-memory verifier
  cannot be compiled into a production build; production must inject a
  real `SessionVerifier` (P5).
- **(w)** The out-of-scope lint fixes listed above were required to
  satisfy the clippy gate under rust 1.100 / clippy 0.1.100 and are
  behavior-preserving (the `conv.rs` change is byte-identical).

**Round 30 complete. P3-M2 implementation landed; stopping before P3-M3
pending owner review.**

## 36. P3-M2 spec re-audit — response-cache redaction, ConnectionReady ordering, proto field numbers, boundary tests (round 31)

### Scope

The owner reissued the P3-M2 acceptance spec with four tightened
requirements before the final report: (1) the CreateGame idempotency
response cache must be separate and narrowly scoped, with its secret
protected by the existing `InvitationToken` abstraction against leakage
through formatting, serialization, logging, or errors; (2) a valid
pre-`ConnectionReady` application frame may be processed, but
`ConnectionReady` must precede its ack on the wire; (3) Protobuf field
numbers must be preserved, additions must take fresh numbers, and reserved
fields must never be reused; (4) extra acceptance rows: issuance format +
256-bit entropy source, the in-memory restart boundary, invalid/missing
credential rejection, and invitation tokens unusable as WebSocket
credentials. This round audits the landed implementation (`e6a4b0d`)
against each requirement and closes the test gaps found.

### Findings — no production-code change required

- **Response cache (§8.8):** `create_requests` is a dedicated
  `HashMap<(PlayerId, CommandId), RecordedCommand>` — separate from token
  verification, which stays hash-only on the game aggregate
  (`token_digest` + `token_consumed`). The cached ack is the domain
  `CommandAck`, whose `GameCreated` variant holds the secret as
  `InvitationToken`: private inner value, redacted `Debug`/`Display`
  (`InvitationToken(<redacted>)`), no `Serialize`/`Deserialize`.
  `game-server` contains no logging/tracing, `CommandAck` has no Serde
  impl, and no error carries a token (`invalid_invitation` is a bare
  subcode). The only read path is `InvitationToken::as_str()` at the
  transport boundary (`conv`). Requirement met; no blocker to report.
- **ConnectionReady ordering (§4.5 rules 6–7, D-4):** the registry never
  queues `ConnectionReady` — `connection_ready_wire_shape` asserts the
  outbox stays empty after the pure conversion — and every protocol test
  drives frames on a fresh session that never saw a `ConnectionReady`,
  with `only_message` asserting the ack is the sole queued message.
  "Queued as the first `ServerMessage`" is the transport's guarantee
  (P3-M4) per the approved D-4 record; the registry-level contract
  (pre-`ConnectionReady` frames processed normally, nothing else injected)
  is exactly what the tests pin.
- **Protobuf field numbers:** diffed `0a3ddab..e6a4b0d` on `chess.proto`
  — every pre-existing field number is preserved; the only removal
  (`MoveApplied.version`, moved to the `GameEvent` envelope per D-2) is
  `reserved 2` and never reused; all additions take fresh numbers
  (`CancelGame` 1–3, `ClientMessage.cancel_game = 14`, `GameCreated`
  3–4, `DrawClaimResult` 3–4, new `CommandAccepted` message +
  `CommandAck` oneof 4, `GameEvent.game_id = 3` + oneof 4–12).
- **Credential rows:** missing → `MissingCredential` and unknown →
  `InvalidCredential` are covered by the `security::dev` unit tests and
  by `upgrade_binds_the_principal_identity`; an invitation token presented
  as a `Ticket` credential is rejected with `InvalidCredential` (§9.6: an
  invitation token is never a transport credential).

### Landed

- `tokens::tests::issuance_uses_256_bits_of_entropy` — pins the 32-byte
  (256-bit) issuance width, the 43-character URL-safe Base64 no-pad wire
  form, canonical parse, and the wire→digest binding.
- `idempotency_concurrency::create_replay_does_not_survive_a_restart` —
  the restart boundary: a fresh registry (different RNG seed, so the stale
  secret is genuinely stale) loses the old game (`GAME_NOT_FOUND`), mints
  a brand-new game for the same `command_id` instead of replaying the ack,
  and rejects the original token
  (`NOT_AUTHORIZED/invalid_invitation`). No restart-recovery claim — that
  is P3-M3 durable-store scope.

### Quality gates (re-run after the additions)

- `cargo fmt --all --check` — clean.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` —
  zero warnings (the four cargo manifest notices are unchanged).
- `cargo test --workspace` — all suites ok; game-server lib 15 passed,
  idempotency_concurrency 6, lifecycle 9, protocol 12, errors 8.
- `cargo test -p game-server --features dev-auth` — all ok; lib 19
  passed, protocol 13.
- Protoc regeneration with the pinned 37.0 binary: `git diff` on
  `crates/chess-protocol/src/gen` is empty — the generated code matches
  the pinned toolchain.

**Round 31 complete. P3-M2 remains complete and stopped before P3-M3
pending owner review.**

## 37. P3-M2 review fixes — ordered publication, constant-time comparison, cancelled-game consistency (round 32)

Round 31 was reviewed against the approved scope (ADR-0009 rev. 2;
§14A D-1/D-2/D-4/D-5, ref `0a3ddab`). Three fixes were raised; all
three landed in this round.

### Fix 1 — per-game ordered publication (§8.2 step 11)

- **Problem.** The submitting thread dropped both the game lock and the
  registry mutex *before* running `publish`. Two ordered-publication
  races followed: (a) a second command for the same game could commit
  and publish while the first command's publication was still in
  flight, so events for one game could reach subscribers out of order
  or interleaved with a stale snapshot; (b) `create_game` never took a
  per-game lock at all, so `GameCreated` publication raced any later
  command's publication for the new game.
- **Fix.** Publication now runs on the submitting thread *while still
  holding that game's lock*, with the registry mutex dropped first:
  - `submit_mutating` releases only `state` before publishing; the
    game lock guard survives across both the event and the terminal
    snapshot publication, then drops at scope end.
  - `create_game` takes the new game's lock via `game_lock` before the
    commit-path registry-mutex acquisition (after the pre-lock
    idempotency lookup, mirroring `submit_mutating` step 2), and holds
    it across the `GameCreated` publication. `game_lock` reuses an
    existing entry, so a speculative command for the fresh id and the
    create path serialize on the same lock.
  - Lock order remains game lock → registry mutex, never the reverse.
    No cycle is possible: no thread ever holds the registry mutex
    while waiting for a game lock (`game_lock` acquires and releases
    the registry mutex internally; `snapshot` and the idempotency
    replay lookups take the mutex without any game lock).
- **Contract.** The `EventPublisher` trait doc now pins the calling
  contract: implementations run on the submitting thread while that
  game's lock is held; a slow implementation delays that game's later
  commands only, never the registry or other games; implementations
  must not call back into the registry and should not block
  indefinitely.
- **Determinism note (honest record).** The race being fixed lived in
  a scheduling window (commit → drop locks → publish entry) with no
  injectable hook, so no test can deterministically fail against the
  *old* code — a regression test would need to reproduce a narrow
  thread-scheduling window, which is not deterministic. The new suite
  therefore pins the *invariant* under the strongest interleaving the
  harness can force: a `GatedPublisher` that holds each gated
  publication at the `publish` call and releases them in FIFO order.
  Under the fixed implementation these are deterministic; under the
  old code they would be flaky at best. This is the honest reasoning
  for why the tests assert invariants rather than a red-then-green
  reproduction of the race.

### Fix 2 — constant-time digest comparison (`subtle`)

- **Problem.** `tokens/mod.rs` compared token digests with a
  hand-rolled XOR/accumulator loop — the pattern looks constant-time
  but is not guaranteed to be (the compiler may vectorize or short-
  circuit the accumulator).
- **Fix.** Added `subtle = "2.6"` to `[workspace.dependencies]` and
  `crates/game-server/Cargo.toml`; `constant_time_eq` now delegates to
  `subtle::ConstantTimeEq::ct_eq`. The fixed-length pre-check (length
  mismatch returns false before the loop) is retained, since a length
  leak is not secret; the comparison itself is now audited constant-
  time by `subtle`.

### Fix 3 — `GAME_NOT_ACTIVE/already_finished` vs `/cancelled` (no owner decision needed)

- **Resolution.** The approved §14A D-1 text settles this without a
  new decision: a cancelled game is in lifecycle `Finished` with
  `GameResult::Cancelled`; post-cancellation commands are rejected
  with `GAME_NOT_ACTIVE/already_finished`, and the `cancelled`
  subcode is *reserved* (multiplayer.md §10) — never emitted by
  P3-M2. The implementation already matched; only the docs, comments,
  and tests needed to say so:
  - `chess.proto` `CancelGame` comment: "the creator may cancel" →
    "either seated player may cancel" (D-1 authorization), regenerated
    with the pinned protoc 37.0 — doc-comment lines only, all field
    numbers untouched.
  - `multiplayer.md` §4.3: "(§14A D-1, if approved)" → "(§14A D-1,
    approved)"; the stale rev. 5 note ("no protocol command yet")
    replaced by the rev. 6 note recording the D-1 approval and the
    landed `CancelGame`/`GameCancelled` behavior, including that the
    `cancelled` subcode remains reserved and is never emitted.
  - `error.rs` `game_not_active` doc comment now lists the emitted
    subcodes and records `cancelled` as reserved.
- **Test.** `lifecycle::cancelled_game_rejects_later_commands_with_
  already_finished` — after a v0 cancel, every mutating command
  (`start`, `move`, `resign`, `offer_draw`, `claim_draw`, a second
  `cancel`) is rejected with `already_finished`; the snapshot stays
  `Finished`/`Cancelled` at version 1; a join with the expired
  invitation token is rejected as `not/invalid_invitation` (§9.6),
  not as a lifecycle error.

### Landed

- `crates/game-server/tests/publication_order.rs` — 4 tests:
  `create_publishes_before_any_later_command_for_the_game` (a later
  command's commit cannot overtake `GameCreated` publication while the
  first publication is gated), `consecutive_commands_publish_in_
  commit_order` (two queued moves publish event+snapshot in commit
  order at their committed versions), `terminal_transition_publishes_
  event_then_snapshot_at_the_same_version` (resign publishes event
  then snapshot, both at version 3), and
  `a_gated_publication_never_blocks_another_game` (while game X's
  terminal publication is gated, game Y's cancel commits and publishes
  normally — the per-game lock scopes the delay). The suite needed two
  fixes while landing: `CancelGame` is terminal (§4.4), so its
  publications are event + snapshot and the gated tests must release
  both; and the `Condvar` must live outside the `Mutex`-guarded struct
  for `Condvar::wait` to type-check.
- `crates/game-server/tests/lifecycle.rs` — the cancelled-game test
  above.

### Quality gates (re-run after the fixes)

- `cargo fmt --all --check` — clean.
- `cargo clippy --workspace --all-targets --all-features -- -D
  warnings` — zero warnings (the four cargo manifest notices are
  unchanged).
- `cargo test --workspace` — all suites ok; game-server lib 15 passed,
  publication_order 4, lifecycle 10, idempotency_concurrency 6,
  protocol 12, errors 8.
- `cargo test -p game-server --features dev-auth` — all ok; lib 19
  passed, protocol 13, publication_order 4.
- Protoc regeneration with the pinned 37.0 binary: `git diff` on
  `crates/chess-protocol/src/gen` shows doc-comment lines only — no
  field numbers or wire types changed.

**Round 32 complete. P3-M2 remains complete and stopped before P3-M3
pending owner review.**

## 38. P3-M2 follow-up review — publication-order test discrimination and lock-registry lifecycle (round 33)

Two questions were raised against the round-32 fixes (`e9f278d`): (1)
does the publication-order implementation *and its tests* genuinely
prove that per-game events cannot publish out of committed-version
order; (2) can the per-game lock registry accumulate unused lock
entries. No registry implementation change was necessary; the changes
landed are a test-strength improvement and a stale-doc fix.

### Q1 — publication ordering: implementation verified, tests strengthened

**Implementation (verified, unchanged).** All three `publish` call
sites — `create_game` (`registry/mod.rs:293`), the mutating event
(`:354`), and the terminal snapshot (`:357`) — run on the submitting
thread *after* `drop(state)` and *while holding the per-game lock*
(`_guard` from `:260`/`:313`, dropped at scope end). `game_lock`
(`:223-226`) clones the `Arc` under the registry mutex and releases
the mutex *before* the game lock is taken, so no thread ever waits on
a game lock while holding the registry mutex — no lock-order cycle.
`create_game` takes the new game's lock (`:259-260`) before the
commit-path registry-mutex acquisition (`:261`), after the pre-lock
idempotency lookup (`:238-245`), mirroring `submit_mutating`. The
`RequestSync`/snapshot path takes only the registry mutex and never
publishes, and `handle_frame` processes one command per frame with no
lock held across frames. A second command for a game therefore cannot
commit — let alone publish — while an earlier publication for that
game is in flight: per-game publication order equals commit order,
structurally.

**Test honesty (the round-32 suite did *not* discriminate).** The four
round-32 tests pinned the invariant but every one of them passed
against the *old* implementation (`a006f8a`): both race tests received
the second command's arrival only *after* `release_next()`, and in the
old code the second thread reached `publish` while the first
publication was still gated (old `submit_mutating` did
`drop(state); drop(_guard);` *before* publishing; old `create_game`
took no game lock at all) — but nothing in the suite asserted the
*absence* of that early arrival, so the bad interleaving went
unobserved. The publish-entry gate alone cannot force the window (the
old code's deschedule point is between lock-drop and publish-entry,
with no hook there).

**Change — presence-window probes.** The two race tests now assert
that while the first publication is gated, *no* second publication for
the game arrives: after spawning the second command and before
`release_next()`, each test calls `rx.recv_timeout(PRESENCE_WINDOW)`
(250 ms) and requires `Err(RecvTimeoutError::Timeout)`. On the fixed
implementation the second command is locked out until the first
publication completes, so the timeout is *structural*, not
timing-dependent. On the old implementation the second command commits
and publishes within microseconds, so the probe reliably receives an
arrival. The only timing element points in the safe direction: it
proves absence, never presence.

**Demonstration of discrimination.** With the pre-fix
`registry/mod.rs` restored from `a006f8a` (test file and everything
else at `HEAD`), `cargo test -p game-server --test publication_order`
fails exactly the two race tests —
`create_publishes_before_any_later_command_for_the_game` ("CancelGame
published ahead of the gated GameCreated") and
`consecutive_commands_publish_in_commit_order` ("move 2 published
ahead of the gated move 1") — while the other two pass (they pin
properties that hold in both implementations). After restoring
`HEAD`, all 4 pass. The other two tests cannot be made to discriminate
by construction: the terminal test publishes event+snapshot
sequentially from one thread (order preserved in both), and the
cross-game test asserts independence, which the old code also had;
they remain invariant/regression guards.

**JoinGame race — not possible.** A second player cannot race
`GameCreated` publication with `JoinGame`: the invitation token is
delivered only in the `GameCreated` ack, which `create_game` returns
*after* publishing. Only the creator can race its own create, and that
interleaving is what the restructured create test covers.

**Stale-doc fix.** `registry/state.rs:143-145` still claimed "the
create path takes only the registry mutex (§8.8)" — contradicted by
the round-32 lock ordering (`create_game` now takes the new game's
lock first). Corrected to state the actual order; doc-only, no
behavior change.

### Q2 — lock-registry lifecycle: bounded growth, no cleanup (accepted)

`RegistryState.locks` (`state.rs:154`) is a
`HashMap<GameId, Arc<Mutex<()>>>`; `game_lock` inserts via
`entry(game_id).or_default()` and nothing ever removes an entry. So
yes, the map grows, from exactly three sources:

1. **One entry per created game** — by design. P3-M2 has no game
   deletion path, so entries live for the process lifetime; each is
   roughly 100 bytes (id + `Arc<Mutex<()>>` + map overhead).
2. **Concurrent duplicate `CreateGame`** — each racer generates its
   own `Uuid::new_v4()` id (`mod.rs:246`) *before* locking; the loser
   of the post-lock replay (`:262-264`) leaves an orphan entry for an
   id that never enters `games`. Bounded by the number of lost
   duplicate-create races.
3. **Commands for unknown game ids** — `submit_mutating` takes
   `game_lock` (`:312`) before the `games.get_mut` check (`:320`), so
   a `GAME_NOT_FOUND` command still leaves an entry. Bounded by client
   behavior; each entry is small.

Sequential idempotent retries do *not* accumulate entries: they hit
the pre-lock lookups (`create_requests` at `:238-245`, `commands` at
`:308-310`) and return before `game_lock` is ever called.

**No cleanup mechanism added — deliberate.** Removing an entry would
break lock identity: a thread holding a cloned `Arc` would keep
serializing on the old mutex while a new `game_lock` call for the same
id would hand out a *different* mutex, splitting the critical section
in two. Safe removal requires refcounting (remove only when no
waiters), a speculative abstraction for a bounded, ~100-byte-per-entry
growth in an in-memory registry that P3-M3 replaces with a durable
store. Recorded as accepted behavior; no code change.

### Landed

- `crates/game-server/tests/publication_order.rs` — module doc
  rewritten (presence-window probe rationale); `PRESENCE_WINDOW`
  constant; probes added to the two race tests; all existing
  assertions retained.
- `crates/game-server/src/registry/state.rs` — stale lock-order doc
  corrected (doc-only).
- No change to `registry/mod.rs` or any other implementation file.

### Quality gates (re-run)

- `cargo fmt --all --check` — clean.
- `cargo clippy --workspace --all-targets --all-features -- -D
  warnings` — exit 0 (the four cargo manifest notices unchanged).
- `cargo test --workspace` — all suites ok; game-server lib 15,
  publication_order 4, lifecycle 10, idempotency_concurrency 6,
  protocol 12, errors 8.
- `cargo test -p game-server --features dev-auth` — all ok; lib 19,
  protocol 13, publication_order 4, lifecycle 10, idempotency 6,
  errors 8.
- `git diff --exit-code -- crates/chess-protocol/src/gen` — clean (no
  proto changes this round).
- Discrimination demo: pre-fix `registry/mod.rs` from `a006f8a` →
  exactly the two race tests fail; restored → 4/4 pass.

**Round 33 complete. P3-M2 remains complete and stopped before P3-M3
pending owner review.**

## 39. Round 34 — unknown-game lock accumulation prevented (preflight existence check)

**Issue (owner-directed correction).** `submit_mutating` acquired the
per-game lock (step 2) *before* the post-lock existence check (step 3),
and `game_lock` allocates a `RegistryState::locks` entry for **every
unseen game id** (`entry(game_id).or_default()`). P3-M2 never removes
lock entries, so repeated commands for arbitrary nonexistent game ids
grew the lock map without bound — one `Arc<Mutex<()>>` per unknown id,
retained forever.

**Lifecycle verification (why the correction is safe).** There is no
game-removal path anywhere in the workspace: `games` is only ever
inserted (`create_game`); no `remove`/`clear`/`retain`/`drain` on
`games` or `locks` exists in any crate. Therefore a successful preflight
existence check remains valid for the duration of the operation — a game
that exists at preflight still exists after the per-game lock is taken.
The authoritative post-lock `games.get_mut` check is retained unchanged.
One narrow window differs: if a concurrent `CreateGame` commits between
a failing preflight and the post-lock check, the pre-fix code could wait
on the new game's lock and then process the command, while the corrected
code returns `GAME_NOT_FOUND` immediately. That window is unreachable
for real clients (a game id and its invitation token are delivered only
in the post-commit `GameCreated` ack), and `GAME_NOT_FOUND` is the same
error the post-lock check produces when the game still does not exist.

**Correction.** `submit_mutating` now performs a preflight
`games.contains_key` check between the step-1 pre-lock idempotency
lookup and step 2 (`game_lock`). Unknown ids are rejected with the
existing `GAME_NOT_FOUND` error *before* any lock entry is allocated.
Recorded-command replays are unaffected (the pre-lock idempotency lookup
still runs first, and a recorded command implies the game existed).
`RequestSync`/`Ping`/`CreateGame` take different paths and are
unchanged; `snapshot` already rejected unknown ids without allocating.
Lock order is untouched: the preflight takes the registry mutex and
releases it before `game_lock` runs.

**Tests.** New unit tests in `registry/mod.rs` (`#[cfg(test)] mod
tests`, direct inspection of `state.locks`/`state.commands`/versions —
no production internals exposed):
- `unknown_game_commands_never_allocate_lock_entries` — 32 fresh
  unknown ids × all nine mutating command variants (JoinGame, StartGame,
  MakeMove, ClaimDraw, OfferDraw, CancelDrawOffer, RespondDrawOffer,
  Resign, CancelGame): every submission returns exactly
  `err::game_not_found()`; `locks.len()`, `commands.len()`, the real
  game's version, and the publication count are all unchanged.
- `commands_for_existing_games_still_commit_and_publish` — control:
  CreateGame then CancelGame on a real game still commits (version
  0 → 1, `CommandAccepted` ack) and publishes exactly 3 times
  (GameCreated + terminal Event + terminal Snapshot); the existing game
  still reuses its single lock entry.

**Discrimination demonstrated.** With the preflight temporarily
disabled, `unknown_game_commands_never_allocate_lock_entries` fails
(`locks.len()` left: 33, right: 1 — one entry per unknown id plus the
created game's); with the preflight restored both tests pass. The
control test passes in both configurations, confirming it pins the
unchanged happy path rather than the fix.

**Existing coverage unchanged and re-run.** Publication-order tests
(4/4, including the round-33 presence-window probes), idempotency and
concurrent duplicate-creation tests (6/6), lifecycle (10/10), errors
(8/8), protocol (13/13 with dev-auth), and the full workspace suite all
pass. CreateGame idempotency and the concurrent duplicate-creation
behaviour are untouched by this correction.

**Remaining known limitation (accepted, unchanged).** Concurrent
duplicate `CreateGame` racers each mint their own `Uuid` before locking;
losers of the post-lock `create_requests` re-check still orphan one lock
entry per losing racer. This is a bounded, one-entry-per-racer effect
distinct from the unbounded unknown-id path fixed here; removing it
would require reference counting or eviction (a new lock-registry
abstraction) and is deferred with the durable-store work (P3-M3). The
`locks` field and `game_lock` docs now state this explicitly.

**Gates re-run (all executed, all green).**
- `cargo fmt --all --check` — ok.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  — exit 0 (only the pre-existing unused-workspace-dependency manifest
  notices).
- `cargo test --workspace` — all suites ok; game-server lib 17 (15 +
  the 2 new unit tests).
- `cargo test -p game-server --features dev-auth` — all ok; lib 21,
  protocol 13, publication_order 4, lifecycle 10, idempotency 6,
  errors 8.
- Focused: `registry::tests` 2/2, `idempotency_concurrency` 6/6,
  `lifecycle` 10/10, `publication_order` 4/4.
- `git diff --exit-code -- crates/chess-protocol/src/gen` — clean (no
  proto changes this round).

**Round 34 complete. P3-M2 remains complete and stopped before P3-M3
pending owner review and explicit authorization.**

## 40. Round 35 — duplicate-`CreateGame` orphan lock entries reclaimed (owner-directed)

**Issue (owner-directed correction).** Round 34 fixed the unbounded
unknown-id path but explicitly deferred one bounded resource growth:
concurrent duplicate `CreateGame` racers. Each racer mints its own
`Uuid`-based `game_id` and, before the post-lock idempotency re-check,
calls `game_lock(game_id)`, which allocates a `RegistryState::locks`
entry via `entry(game_id).or_default()`. The re-check (§8.2 ordering:
game lock → registry mutex) can only run *after* the new game's lock is
taken, so a racer that loses the creation race has already allocated a
lock entry for a `game_id` that is never committed, published, or acked.
P3-M2 never removes lock entries, so each losing racer leaks one entry
permanently — one per losing racer per duplicate creation, unbounded
across retries.

**Root cause (confirmed).** `create_game` runs: pre-lock `create_requests`
lookup → `GameId(Uuid::new_v4())` → token generation → `game_lock(game_id)`
(allocates the entry) → game-lock guard → registry mutex → post-lock
`create_requests` re-check → `replay`. The re-check must run after the
game lock (the round-32 ordering, preserved here), so the loser can only
discover its loss *after* the orphan entry is already allocated. The
pre-lock lookup cannot help the loser: at the moment the loser performs
it, the winner has not yet committed.

**Correction.** On the loser's post-lock replay path — both the
`Ok(replay)` same-payload branch and the `Err(duplicate_command)`
conflicting-payload branch, because the removal runs before
`return replay(recorded, &hash)` — the caller removes the lock entry it
allocated for the fresh, never-committed `game_id`
(`state.locks.remove(&game_id)`) before returning the recorded ack or
the duplicate-command error.

**Safety argument.** The fresh `game_id` exists only in the losing
thread's local variables and in the `locks` map: it is never inserted
into `games`, never published, and never carried in any ack, so no other
thread can know it or hold a reference to its lock. The removal happens
under the registry mutex (the `state` guard is already held), and the
lock order (game lock → registry mutex) is untouched — no new lock is
acquired. The local `lock`/`_guard` keep the mutex alive until the scope
ends, so removing the map entry cannot drop a still-locked mutex. The
winner's entry — the one for the committed game — is a different
`game_id` and is untouched. With no permanent orphan source remaining
(the unknown-game path is preflighted in round 34 and create-losers now
self-reclaim), `locks` converges to one entry per live game.

**Alternatives considered and rejected.**
- *Extra pre-lock re-check before `game_lock`:* narrows the race window
  only; a loser that passes the pre-lock lookup before the winner commits
  still orphans an entry. Not a fix.
- *Lock eviction / reference counting / a generalized lock-registry
  redesign:* out of scope — the owner directed a minimal, scoped fix and
  explicitly deferred any registry abstraction. Not done.
- *Deriving `game_id` deterministically from the idempotency key
  (e.g. UUIDv5):* rejected — it changes observable id values, makes ids
  derivable from client-chosen input, requires a `uuid` v5 feature
  change, and is broader than the scoped fix.

**Tests.** Two new unit tests in `registry/mod.rs` (direct inspection of
`state.locks`/`state.games`/`state.create_requests`/`state.commands` —
no production internals exposed):
- `concurrent_duplicate_create_games_do_not_accumulate_lock_entries` —
  3 waves × 16 racers, each wave a fresh `(player, command_id)` key, all
  racers aligned on a `Barrier`. Per wave: exactly one game is created
  and all 16 racers receive the *same* ack (identical `game_id`,
  invitation token, version 0). Cumulatively: `games.len() ==
  locks.len() == create_requests.len() == commands.len() == 3`, and each
  created `game_id` is present in both `games` and `locks`. A sequential
  replay of the first wave's key then returns the original ack and token,
  and a terminal `CancelGame` on the first game verifies `GameCreated`
  publishes before that game's cancel event and terminal snapshot
  (5 publications total: 3 × `GameCreated` + `GameCancelled` + Snapshot,
  with ordering asserted).
- `concurrent_create_game_conflicting_payload_is_rejected_without_orphan_lock` —
  2 racers share one idempotency key but carry different payloads (White
  vs Black). Exactly one wins (`Ok(GameCreated)`); the loser is rejected
  with `err::duplicate_command("conflicting_payload")`; the registry
  holds one game and one lock entry. This pins the `DUPLICATE_COMMAND`
  contract for a conflicting payload under a shared key.

**Discrimination demonstrated (empirical, reported honestly).** With the
`state.locks.remove(&game_id)` line temporarily disabled, the multi-wave
concurrent test fails **30 of 30 runs** (e.g. `locks.len()` left: 34,
right: 3 — 31 orphan entries across 3 waves), confirming it is a true
regression test for the fix. The conflicting-payload test passes **20 of
20 runs even with the fix disabled**: with only 2 racers the scheduler
runs the winner to completion before the loser reaches the pre-lock
lookup, so the loser takes the pre-lock replay path and never allocates
an orphan. That test therefore verifies the `DUPLICATE_COMMAND` contract
and registry consistency but is *not* a discriminating orphan regression
— the multi-wave test is. Barrier alignment makes racers contend
genuinely, but whether a given loser materializes on the post-lock path
is scheduling-dependent; the "no orphan growth" invariant holds with the
fix regardless and only fails pre-fix when the race occurs, which the
16-racer × 3-wave configuration reliably triggers. With the fix restored
both tests pass and all gates are green.

**Existing coverage unchanged and re-run.** Idempotency/concurrency
(6/6), lifecycle (10/10), publication_order (4/4, including the
round-33 presence-window probes), errors (8/8), protocol (13/13 with
dev-auth), and the full workspace suite all pass. CreateGame idempotency,
publication ordering, and the round-34 unknown-game preflight are
untouched by this correction.

**Remaining known limitation.** None specific to lock accumulation: with
this fix there is no permanent orphan source in the in-memory registry,
so `locks` holds one entry per live game in steady state. Durable
persistence of games/locks and any future lock-registry abstraction
remain deferred to P3-M3 (not started, not authorized).

**Gates re-run (all executed, all green).**
- `cargo fmt --all --check` — ok.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  — exit 0 (only the pre-existing unused-workspace-dependency manifest
  notices).
- `cargo test --workspace` — all suites ok; game-server lib 19 (17 +
  the 2 new unit tests).
- `cargo test -p game-server --features dev-auth` — all ok; lib 23,
  protocol 13, publication_order 4, lifecycle 10, idempotency 6,
  errors 8.
- Focused: `registry::tests` 4/4, `idempotency_concurrency` 6/6,
  `lifecycle` 10/10, `publication_order` 4/4.
- `git diff --exit-code -- crates/chess-protocol/src/gen` — clean (no
  proto changes this round).

**Round 35 complete. P3-M2 remains complete and stopped before P3-M3
pending owner review and explicit authorization.**

## 41. Stage 3.0 — P3-M3 persistence design finalization (documentation only)

**Date:** 2026-12-15. **Round type:** design-package finalization for the
P3-M3 persistence milestone — **documentation only**; no production code,
`.proto`, generated protocol code, manifest, schema/migration file, or
dependency change. No P3-M3 implementation milestone is started or authorized
by this round.

**Stage task.** Produce a complete, internally consistent, owner-reviewable
persistence design package: revise ADR-0005 to rev. 3 (Proposed), update
multiplayer.md to rev. 9 (authority map + §7/§8 persistence sections + §12.1
acceptance + §14A decisions + §15), restructure the roadmap P3-M3 entry into
a gated milestone breakdown, and record the decision register for owner
review.

**Design decisions taken (all proposed — pending owner approval):**

- **D-6 — durable ack representation.** `game_commands.ack_payload TEXT NOT
  NULL` holds a versioned-JSON envelope (`{"v": 1, …}`) of the full accepted
  `CommandAck`; strict decode (unknown `v` ⇒ fail closed, `INTERNAL_ERROR`/
  `persistence`); the ack's `version` must equal the row's `resulting_version`
  (now `BIGINT NOT NULL`); accepted no-ops (processed-but-not-granted draw
  claims) record the **unchanged** version; **`GameCreated` is never stored**
  — creation acks are reconstructed per §8.8 (normative security invariant +
  acceptance test that no stored ack payload contains a token).
- **D-7 — rejected-command policy.** The rev. 8 `outcome`/`error_code`
  columns are **removed**; every recorded row is an accepted/processed
  command (P3-M2 parity with the in-memory `RecordedCommand` store); retried
  ordinary rejections are re-validated against current state. Persisting
  replayable rejections is a different semantic requiring a new explicit
  owner decision — not proposed.
- **D-8 — file-adapter CreateGame idempotency.** Index entry at
  `<data>/create_requests/<player_id>/<command_id>.json`; per-`(player_id,
  command_id)` mutex; ordered writes (atomic game document → atomic index
  entry); ack only after both writes; crash between the writes leaves an
  unreachable orphan game document that restart recovery quarantines (never
  repairs); index entries never deleted; UUID path components validated;
  same §8.8 envelope/AAD/key rules, no plaintext, single-process.
- **D-9 — repository transaction ownership.** The repository owns the
  **complete** state-dependent transaction: `commit_transition` runs the full
  §8.2 sequence (all membership/lifecycle/legality/expected-version checks
  against the locked row), `create_game` owns the §8.8 transaction;
  **`record_command_result` removed** (a command result outside its
  transition transaction breaks §8.4/§8.5 atomicity); **`list_open_games`/
  `GameSummary` deferred to P4**; `load_active_games` added for restart
  recovery; `RepoError` maps to §10 (`persistence` subcode); the in-memory
  registry becomes a post-commit projection/cache.
- **D-10 — raw payload-hash storage.** Both `payload_hash` columns become
  `BYTEA NOT NULL CHECK (octet_length = 32)` holding the raw canonical
  SHA-256 digest — the existing `conv::payload_hash` canonicalization is
  **unchanged**; file adapter stores lowercase hex (64 chars); equality =
  exact byte equality; no constant-time requirement (duplicate detection,
  not a security comparison).

**Token contract:** the §9.6/§8.8 invitation-token contract (32 random
bytes, URL-safe base64 no padding, `"chess.invitation-token.v1"`-prefixed
SHA-256 hash-only verification, constant-time compare, 61-byte AES-256-GCM
envelope + AAD, ciphertext retained while semantic replay is promised, no
plaintext persistence, stable externally provisioned key, fail closed,
rotation deferred) is **preserved verbatim**. No architecture-level change
to the approved token-recovery design is proposed; D-6/D-8 reuse the
existing envelope and reconstruction path.

**Dependency-selection classification (AGENTS.md rule).** SQL driver/
tooling (SQLx feature selection), async-trait, the concrete AES-GCM crate,
and CI PostgreSQL provisioning are **implementation choices** for the
authorized P3-M3 milestones — **not** owner decisions and not a design
blocker. The ADR no longer claims any driver is "verified".

**Real-PostgreSQL acceptance requirement (multiplayer.md §12.1).** P3-M3
must provide a real PostgreSQL environment (CI service container or
Testcontainers — mechanism is the milestone's implementation choice) and
pass: concurrent same-key `CreateGame`; same-key/different-payload ⇒
`DUPLICATE_COMMAND`; concurrent same-game commands (stale ⇒ `STALE_VERSION`,
identical retries ⇒ post-lock replay); rollback; `23505` recovery;
`40P01`/`40001` bounded retry; atomic persistence (state + moves + command
result + CreateGame recovery data); restart/reconnect recovery; token
recovery + key-unavailable fail-closed. Mocks prove application logic only.

**Documents changed this round:**

- `docs/architecture/decisions/0005-persistence.md` — **rev. 3 (Proposed —
  Pending Owner Approval)**: false "SQLx is verified" claim removed; the
  five-table schema (token fields, recovery contract, resolved authority
  ambiguity) restated; §1 repository abstraction (D-9); §2 schema with the
  D-6/D-7/D-10 changes and the no-plaintext-token-in-ack invariant; §3
  durable ack representation; §4 rejected-command policy (owner approval
  required to change the semantics); §5 the token contract preserved
  verbatim with a per-adapter compliance table; §6 payload-hash
  representation; §7 file adapter (index, ordered writes, orphan quarantine,
  single-process, restart recovery); §8 retention; §9 provider switching;
  §10 PostgreSQL integration-test acceptance requirements; revision history.
- `docs/architecture/multiplayer.md` — **rev. 9 (Proposed)**: header/status;
  §1.1 authority map (persistence rows + roadmap rev. 9); §7.2 trait
  finalized (D-9); §7.3 schema + new §7.3a/§7.3b/§7.3c (D-10/D-6/D-7); §7.4
  invariants added; §7.7 file-adapter CreateGame index + crash safety (D-8)
  + restart recovery; §8.2 step 11 + stored-results paragraph + stale
  step cross-reference fixed; §8.8 file-adapter form; §12.1 real-PG
  acceptance requirement; §14A header, D-3 expansion, **new proposed
  decisions D-6…D-10** + the explicit no-token-contract-change statement;
  §15 rev. 9 entry.
- `docs/architecture/implementation-roadmap.md` — **rev. 9**: header/status;
  P3-M3 gate note (ADR-0005 rev. 3 + D-6…D-10 + D-3 `GameRecord`; no
  milestone authorized); scope/acceptance updated to the rev. 9 contract;
  dependencies updated (rev. 2 → rev. 3 approval; approval of ADR-0009 /
  D-1 / D-2 / D-4 / D-5 does not imply ADR-0005 or D-3 approval); **milestone
  breakdown M3.0–M3.5** (each with scope, exclusions, dependencies,
  acceptance, deliverable, gate); approval-gate list and ADR status snapshot
  updated; revision-history row 9.

**Verification performed:** docs-only diff confirmed (`git diff --stat`
touches only `docs/`); no stale references to the removed `outcome`/
`error_code` columns, `record_command_result`, `list_open_games`,
`payload_hash TEXT`, or "ADR-0005 rev. 2 approval" outside historical/
decision-text contexts; no "SQLx is verified" claim remains; the
§9.6/§8.8 token contract text is unchanged.

**Owner decision register (proposals requiring approval before P3-M3):**
D-3 (type placement), D-6, D-7, D-8, D-9, D-10, and ADR-0005 rev. 3 as a
whole — each recorded with current state, proposed resolution, alternatives,
consequences/trade-offs, and its P3-M3 blocking statement in multiplayer.md
§14A and ADR-0005 rev. 3. Implementation choices deliberately **excluded**
from the register: SQL-driver/tooling selection, async-trait, AES-GCM crate,
CI PostgreSQL provisioning, JSON envelope serialization details.

**Round 41 complete.** Documents: multiplayer.md rev. 9, ADR-0005 rev. 3,
roadmap rev. 9 — all **Proposed**; awaiting owner review and explicit
approval. **No implementation authorized; P3-M3 remains stopped before
M3.0.**

---

## 42. Round 42 — Final P3-M3 documentation consistency correction (documentation only)

- **Date:** 2026-12-15. Stage 3.0 baseline: commit `4e648f0`
  (`docs(persistence): finalize ADR-0005 rev.3 design`). Design package
  unchanged in substance: ADR-0005 rev. 3, `multiplayer.md` rev. 9,
  `implementation-roadmap.md` rev. 9.
- **Task:** correct stale metadata, contradictory status statements, and
  cross-document inconsistencies only. **No implementation or milestone
  authorization granted.** Technical substance of D-3 and D-6…D-10 untouched.

### 42.1 Corrections applied

- **ADR-0005 rev. 3 opening (audited, no change needed):** the file already
  identified rev. 3 metadata, referenced `multiplayer.md` rev. 9, described
  all five tables (`games`, `game_players`, `game_moves`, `game_commands`,
  `create_requests`), contained no "verified SQLx 0.9" claim (driver
  selection explicitly an implementation choice), and its revision history
  entries are clearly historical. Verified against the rev. 3 body; no edit
  required.
- **`multiplayer.md` §2 crate table:** `chess-models` responsibility list no
  longer includes "game summary/DTOs" as an established responsibility; a
  new note below the table marks `GameRecord` (P3-M3), `GameSummary` (P4),
  and `ConnectionId` (P4) placements as **proposed under §14A D-3, pending
  owner approval**, not existing in source.
- **`multiplayer.md` §4.3 operation-surface table:** `CancelGame` row added
  (either seated player; `Finished(cancelled)`, `version` +1,
  `GameCancelled`; valid in `WaitingForPlayers`/`Ready`) — it was present in
  the ack table, lifecycle tables, and §14A D-1 but missing from the
  operation surface.
- **`multiplayer.md` §4.2 proto sketch:** `CancelGame` comment corrected
  from "§14A D-1 (proposed); lands at P3-M2 if approved" to "approved
  2026-12-15; landed at P3-M2 (ref `0a3ddab`)".
- **`multiplayer.md` D-2 status wording (normative text):** §4.3 ack-table
  paragraph, §4.4 ack contract, and §4.4 event-set note no longer describe
  §14A D-2 as *proposed* / "if approved"; the envelope-normalization note
  now records P3-M2 as completed (2026-12-15). Historical rev. 5/6 notes
  describing the then-status are retained and §1.3 gained an explicit
  status-update sentence (D-1/D-2/D-4/D-5 approved 2026-12-15; D-3
  proposed; D-6…D-10 proposed).
- **`multiplayer.md` §7.2:** `GameRecord` placement marked "**proposed**"
  per §14A D-3.
- **`multiplayer.md` §14A header + sections list:** now state
  Stage 2.5 = D-1/D-2/D-4/D-5 approved 2026-12-15, D-3 proposed; Stage 3.0
  = D-6…D-10 proposed (previously the header could read as if all Stage 2.5
  proposals were approved).
- **`multiplayer.md` §15:** Round 42 reconciliation recorded as an
  in-rev. 9 amendment note (Stage 2.9 precedent); no revision bump.
- **`implementation-roadmap.md` P3-M1 acceptance note:** D-3 ownership
  assignment re-marked as a **proposal** (unapproved); the `CancelGame`
  inconsistency note now records D-1 as approved 2026-12-15 and landed at
  P3-M2 (previously "resolved as proposed decision").

### 42.2 Verification performed

- Full diff review; documentation-only (4 files: `multiplayer.md`,
  `implementation-roadmap.md`, `review-notes.md`, and ADR-0005 verified
  unchanged this round).
- Stale-reference sweep: no live "ADR-0005 rev. 2" / "multiplayer rev. 8"
  authority claims, no four-table schema claims, no verified-SQLx claims;
  remaining mentions are historical revision notes.
- D-1/D-2/D-4/D-5 shown approved in all current normative sections;
  D-3 and D-6…D-10 proposed everywhere; `CancelGame` consistent across
  §4.2/§4.3/§5.1/ack tables/§14A.
- Roadmap P3-M3 gate intact: M3.0 requires owner approval of ADR-0005
  rev. 3 + D-6…D-10 (+ D-3 placement) before any implementation; approval
  of ADR-0009 / D-1 / D-2 / D-4 / D-5 does not approve ADR-0005, D-3, or
  D-6…D-10 anywhere in the package.
- No code, tests, manifests, dependencies, migrations, schemas, `.proto`,
  or generated files touched.

### 42.3 Owner decision register (unchanged by this round)

- **Approved:** §14 decisions 1–7 (2026-12-14); ADR-0002, ADR-0003 rev. 3,
  ADR-0006 rev. 4, ADR-0007, ADR-0009 rev. 2; §14A D-1, D-2, D-4, D-5
  (2026-12-15, ref `0a3ddab`).
- **Proposed — pending owner approval:** ADR-0005 rev. 3; §14A D-3, D-6,
  D-7, D-8, D-9, D-10; `multiplayer.md` rev. 9 (architecture as a whole);
  roadmap rev. 9.

**Round 42 complete.** Package suitable for explicit owner approval.
**No implementation authorized; P3-M3 remains stopped before M3.0.**

## 43. Round 43 — Final protocol decision documentation reconciliation (documentation only)

Round 43 corrects the three stale normative statements in
`multiplayer.md` identified by the independent review of the Round 42
package (Round 42 commit `ef3abbd`). Documentation-only; no technical
contract, implementation, or owner-decision status changed.

### 43.1 Corrections applied (`multiplayer.md`, within rev. 9)

- **§14A D-1 (CancelGame):** the pre-decision snapshot is relabeled
  **"Historical state at proposal time (2026-12-14/15 — superseded)"**;
  "Proposed resolution" → **"Resolution (approved 2026-12-15; implemented
  at P3-M2)"**; the compatibility bullet now records the 1.0 → 1.1 bump as
  **landed at P3-M2 (completed 2026-12-15)** instead of "when P3-M2 lands
  it"; a new **Implementation status** bullet states the command is present
  in the `chess.proto` surface, §4.2/§4.3 tables, §5.1 lifecycle, and the
  server implementation, and that "Resign-like outcome" survives only as a
  historical note. Cancellation semantics, authorization, error behavior,
  and event behavior unchanged.
- **§14A D-2 (acks + events):** the old three-variant / single-event
  snapshot is relabeled historical; "Proposed resolution" → **"Resolution
  (approved 2026-12-15; implemented at P3-M2)"**; compatibility records the
  1.0 → 1.1 bump as landed; a new **Implementation status** bullet states
  the current ack set (`GameCreated`/`MoveAccepted`/`DrawClaimResult`/
  `CommandAccepted`), that every ack carries `command_id` + authoritative
  `version`, and that the lifecycle variants are **part of the current
  `GameEvent` set** (§4.4), not pending additions. Message fields, variant
  names, event semantics, ordering, and versioning rules unchanged.
- **§4.4 event-set lead-in:** "(current: `MoveApplied`; the lifecycle
  variants below were approved…)" → the current set is explicitly
  `MoveApplied` **plus** the lifecycle/state variants; no variant is
  described as a proposed or future addition.
- **§14A D-4 (protocol version):** the pre-decision snapshot is relabeled
  historical; "pin the current values major = 1, minor = 0" → **"pin the
  original baseline values major = 1, minor = 0 (protocol 1.0)"**; a new
  **Baseline vs current version** bullet records that D-2's approved
  additive changes landed at P3-M2 with the §4.5 rule 3 minor bump, so the
  **current pinned protocol version is 1.1** (`PROTOCOL_MINOR = 1`); the
  approval-status bullet distinguishes the 1.0 baseline from current 1.1.
  Major/minor mismatch behavior, negotiation sequence (§4.5 rules 6–7), and
  implementation unchanged.

### 43.2 Verification performed

- Read the complete D-1, D-2, D-4 entries; checked §4.2 (envelope sketch),
  §4.3 (operation + ack tables), §4.4 (ack contract + event table) against
  them — all consistent: `CancelGame` present in §4.2/§4.3/§5.1, `CommandAccepted`
  in the ack table, lifecycle variants in the current event table.
- Stale-wording sweep: no live claims of a missing `CancelGame`, a
  three-variant ack set, a single-event set, D-2 additions awaiting P3-M2,
  or protocol 1.0 as the current pinned version. Remaining "eleven
  commands" / "three variants" / "1.0" mentions are inside explicitly
  labeled historical blocks or §15 revision-history entries.
- Protocol version **1.1** documented consistently (§14A D-1/D-2/D-4
  implementation-status and baseline bullets); `PROTOCOL_MINOR = 1`.
- Decision statuses unchanged: D-1/D-2/D-4/D-5 approved (2026-12-15, ref
  `0a3ddab`); ADR-0005 rev. 3, D-3, D-6…D-10, the architecture as a whole,
  and roadmap rev. 9 remain **proposed**. Approval of D-1/D-2/D-4 does not
  approve ADR-0005, D-3, D-6…D-10, or the document.
- P3-M3 approval gate untouched; no source, tests, manifests, dependencies,
  migrations, schemas, `.proto`, or generated files changed; only
  `multiplayer.md` and this file modified.

### 43.3 Owner decision register (unchanged by this round)

- **Approved:** §14 decisions 1–7 (2026-12-14); ADR-0002, ADR-0003 rev. 3,
  ADR-0006 rev. 4, ADR-0007, ADR-0009 rev. 2; §14A D-1, D-2, D-4, D-5
  (2026-12-15, ref `0a3ddab`).
- **Proposed — pending owner approval:** ADR-0005 rev. 3; §14A D-3, D-6,
  D-7, D-8, D-9, D-10; `multiplayer.md` rev. 9 (architecture as a whole);
  roadmap rev. 9.

**Round 43 complete.** Package suitable for explicit owner approval.
**No implementation authorized; P3-M3 remains stopped before M3.0.**

---

## 44. Round 44 — Minor version bump attribution clarification (documentation only)

Recorded as a within-rev. 9 amendment to `multiplayer.md` (commit `4639eb3`,
parent `900080d`): the D-4 **Baseline vs current version** and **Approval
status** entries now attribute the protocol 1.0 → 1.1 minor bump jointly to
the approved D-1 (`CancelGame`) and D-2 (`CommandAccepted`, lifecycle
events, ack fields) additive changes; the current pinned protocol version
remains major 1, minor 1 (`PROTOCOL_MINOR = 1`). No technical contract,
decision status, or code changed; `multiplayer.md` only.

---

## 45. Round 45 — Record owner approval of ADR-0005 rev. 3 and D-3, D-6…D-10 (documentation only)

The owner explicitly approved, dated **2026-12-15**:

1. **ADR-0005 rev. 3** — Persistence Architecture (five-table schema,
   repository abstraction, durable acks, accepted-command policy, file
   adapter, payload hashes).
2. **§14A D-3** — Deferred domain type placement (`GameSummary`/
   `GameRecord` → `chess-models`; `ConnectionId` → `game-server`).
3. **§14A D-6** — Durable acknowledgement replay (versioned JSON
   `ack_payload`; `GameCreated` never stored; accepted no-ops record the
   unchanged version).
4. **§14A D-7** — Accepted-command persistence policy (`outcome`/
   `error_code` removed; recorded rows = accepted/processed commands).
5. **§14A D-8** — File adapter CreateGame idempotency (`<data>/create_requests/
   <player_id>/<command_id>.json` index; ordered writes; orphan quarantine).
6. **§14A D-9** — Repository transaction boundary (repository owns the full
   §8.2 transaction; `record_command_result` removed; `list_open_games`
   deferred to P4).
7. **§14A D-10** — Payload-hash representation (`BYTEA NOT NULL CHECK
   (octet_length(...) = 32)` in PostgreSQL;
   lowercase hex in the file adapter; canonicalization unchanged).

### 45.1 Files changed (documentation only)

- `docs/architecture/decisions/0005-persistence.md` — header **Status** →
  **Approved** (rev. 3, owner-approved 2026-12-15; documentation only, no
  implementation authorized); authoritative-contract note updated (the
  *proposed* markers for D-6…D-10 are historical); §1/§2/§3/§4/§6/§7
  headings and the §2 change-table decision labels updated to
  approved/approved-2026-12-15; revision-history entry appended recording
  the approval with **no revision bump** (the approved text is the rev. 3
  text exactly as reviewed). Technical content unchanged.
- `docs/architecture/multiplayer.md` (within rev. 9) — header status block
  and Date line updated; sections list updated; authority-map row for
  ADR-0005 rev. 3 → Approved 2026-12-15; §1.3 gains a Round 45 status
  update; §2 crate-boundary blockquote for D-3 → approved; §7.2
  `GameRecord` marker → approved; rev. 9 summary paragraph annotates
  ADR-0005 rev. 3 as Approved; §14A header and preamble updated (D-3 and
  D-6…D-10 approved 2026-12-15; all of D-1…D-10 now approved; no
  implementation authorized); D-3 resolution relabeled
  "Resolution (approved 2026-12-15)" and approval status updated; D-6…D-10
  resolutions relabeled "Resolution (approved 2026-12-15; …)" and approval
  statuses updated; D-5's stale "Proposed resolution" label corrected to
  "Resolution (approved 2026-12-15; bounded P3-M2 scope)"; §15 gains a
  Round 45 within-rev. 9 note. Technical substance of every decision
  unchanged.
- `docs/architecture/implementation-roadmap.md` (within rev. 9, status
  remains **Proposed**) — header dependency note updated; P3 intro note
  updated; P3-M1 dependency note (D-3 approved); P3-M3 gate rewritten
  (approvals recorded 2026-12-15; **implementation still requires separate
  owner authorization**); P3-M3 dependencies updated; **M3.0 marked
  complete (2026-12-15, round 45)** with the implementation gate preserved;
  owner-approval-gate paragraph reconciled (D-1…D-10 all approved;
  documents remain Proposed); approval-gate list M3 row updated; ADR status
  snapshot updated (0005 rev. 3 Approved; D-1…D-10 all approved; 0001/
  0004/0008 remain Proposed); revision-history row 9 gains a Round 45
  within-rev. 9 note.
- `docs/architecture/decisions/0003-crate-layout.md` — the authoritative-
  contract parenthetical about §14A D-3 updated from "*proposal*, to be
  folded into this ADR only if approved" to approved 2026-12-15 with the
  fold-in deferred to this ADR's next revision (status note only; the D-3
  assignments are not folded into the ADR body this round).
- `docs/architecture/review-notes.md` — this record appended.

### 45.2 Preserved distinctions

- **Approved (unchanged):** §14 decisions 1–7 (2026-12-14); ADR-0002,
  ADR-0003 rev. 3, ADR-0006 rev. 4, ADR-0007, ADR-0009 rev. 2; §14A
  D-1/D-2/D-4/D-5 (2026-12-15, ref `0a3ddab`).
- **Newly approved (this round, 2026-12-15):** ADR-0005 rev. 3; §14A D-3,
  D-6, D-7, D-8, D-9, D-10 — documentation-only approvals.
- **Still Proposed:** ADR-0001, ADR-0004, ADR-0008; `multiplayer.md` rev. 9
  (architecture as a whole); `implementation-roadmap.md` rev. 9.
- **Not authorized:** P3-M3 implementation (M3.1+), and every later
  milestone. The P3-M3 gate in the roadmap still requires separate owner
  authorization before any code lands.

### 45.3 Verification

- Stale-reference scan: no live text describes ADR-0005 rev. 3 or D-3/
  D-6…D-10 as Proposed/pending; remaining "proposed" occurrences are
  historical revision-history entries or unrelated usages ("not proposed",
  ADR-0006/ADR-0009 internal D-numbers).
- No unrelated Proposed ADR or decision was marked Approved (0001/0004/
  0008 untouched).
- Only the five documentation files above changed; no Rust source, tests,
  manifests, dependencies, migrations, schemas, `.proto`, generated code,
  CI workflows, or configuration touched.

**Round 45 complete.** Documentation-only status record. **No
implementation authorized; P3-M3 remains stopped before M3.1.**

---

## 46. Round 46 — Final persistence documentation notation and reference correction (documentation only)

Corrections identified during the independent review of Round 45 commit
`764d13b`. Documentation only; no owner-approved decision or technical
semantics changed; no revision bumps (reference/notation-only corrections
recorded as within-rev. 9 amendments where applicable).

### 46.1 PostgreSQL BYTEA notation

PostgreSQL `BYTEA` does not accept a length modifier (`BYTEA(32)`,
`BYTEA(61)` are not valid type notation). Corrected to plain `BYTEA` with
explicit `CHECK (octet_length(column) = N)` constraints, matching the
authoritative §7.3 DDL in `multiplayer.md`:

- `decisions/0005-persistence.md` §5 adapter table:
  `games.invitation_token_hash BYTEA(32)` → `BYTEA NOT NULL CHECK
  (octet_length(invitation_token_hash) = 32)` (matches §7.3 DDL verbatim);
  `games.invitation_token_encrypted BYTEA(61)` → `BYTEA`, with a note that
  the §7.3 DDL declares the column `BYTEA NULL` and the 61-byte §8.8
  envelope length is enforced by the envelope layout/decryption checks, not
  a column `CHECK` (the authoritative DDL carries no length check on this
  column; adding one would have diverged from it).
- `implementation-roadmap.md` M3.2 scope: "BYTEA(32) hashes" → "raw
  32-byte `BYTEA` payload hashes with `CHECK (octet_length(...) = 32)`".
- `review-notes.md` Round 45 D-10 approval record: `BYTEA(32)` →
  `BYTEA NOT NULL CHECK (octet_length(...) = 32)`.
- `multiplayer.md` §1.3 rev. 9 summary paragraph (live text): `BYTEA(32)`
  → `BYTEA NOT NULL CHECK (octet_length(...) = 32)`.

### 46.2 ADR-0003 authoritative reference

`decisions/0003-crate-layout.md`: the authoritative-contract reference
updated from `multiplayer.md` rev. 8 to **rev. 9** (§2 and §4.6; the
reference-history parenthetical extended with "Round 46: rev. 8 → rev. 9 —
reference-only"), and the §4 wiring-rules source reference updated likewise.
The Context paragraph's historical citation of rev. 8 (the document version
Phase 2 consolidation was based on) is preserved. ADR-0003 rev. 3 content
and the Round 45 D-3 approval record are unchanged.

### 46.3 Repository-wide consistency check

Remaining `BYTEA(32)`/`BYTEA(61)` occurrences are historical records that
describe superseded states or past corrections and cannot be mistaken for
the current schema: `multiplayer.md` §1.3 Stage 2.9 note and §15 rev. 8/
rev. 9 entries; `implementation-roadmap.md` revision-history rows 8–9;
`overview.md` Stage 2.9 note; `review-notes.md` rounds 27/41 issue records.
These are preserved per the round's historical-reference rule.

Verified unchanged: the five-table schema (§7.3 DDL untouched); D-10
meaning (raw 32-byte payload hashes as `BYTEA` + length check in PG;
lowercase hex in the file adapter); invitation-token digest storage
(raw 32-byte `BYTEA` + `CHECK (octet_length = 32)`); the 61-byte
AES-256-GCM envelope with its key-version/nonce/ciphertext/tag/AAD
contract; ADR-0005 rev. 3 and §14A D-3/D-6…D-10 **Approved**; the overall
`multiplayer.md` rev. 9 architecture and roadmap **Proposed**; **P3-M3
implementation (M3.1+) still requires separate owner authorization**.

**Round 46 complete.** Documentation-only notation/reference corrections.
**No implementation authorized; P3-M3 remains stopped before M3.1.**

## 47. Round 47 — P3-M3.1: persistence types and repository abstraction

Owner-authorized **M3.1 only** (types + interface boundary; no adapters).
Baseline `9a9940d` (Round 46). No architecture-document changes; no
dependency changes; P3-M2 registry behaviour untouched (registry not
rewired — the repository is additive and not yet consumed by the
registry).

### 47.1 `GameRecord` / `GameMove` (chess-models)

New `crates/chess-models/src/record.rs`: the §7.2 repository read model,
pure data, mapping the §7.3 schema one-to-one (`games.id`→`game_id`,
`current_version`→`version`, `lifecycle_state`, `initial_fen`,
`result`/`result_reason`, `created_at`/`updated_at`/`finished_at`/
`archived_at` as RFC 3339 strings, `invitation_token_hash` as the raw
32-byte SHA-256 digest, `invitation_token_encrypted` as the optional
§8.8 envelope bytes, `game_players` rows→`seats`, `game_moves` rows→
`moves`). `GameMove { ply, uci, san: Option<String>, created_at }`:
`uci` is the authoritative reconstruction record (§7.5); `san` is
derived/display-only and NULL-able. Derives `Debug, Clone, PartialEq, Eq,
Serialize, Deserialize` within the §2 allow-list (`serde`, `uuid` only).
No `InvitationToken` field exists — the type cannot carry a plaintext or
redacting token object; only the digest and envelope bytes. Command
idempotency rows stay repository-internal (§8.2/§8.8), not part of the
read model. Crate docs updated: `GameRecord` removed from the
"deliberately deferred" list (`GameSummary`, `ConnectionId` remain
deferred). `chess-models` gains no dependency on `chess-core`,
`chess-protocol`, or any infrastructure crate (enforced by
`tests/dependency_boundary.rs`).

### 47.2 Repository abstraction (game-server)

New `crates/game-server/src/repository/` (`mod.rs` + test-only
`fake.rs`), re-exported from `lib.rs`. Four methods per §7.2 / ADR-0005
rev.3 §1: `create_game(CreateGameRequest) -> GameRecord`,
`load_game(GameId) -> Option<GameRecord>`, `load_active_games() ->
Vec<GameRecord>` (non-terminal states only, §7.8), and
`commit_transition(Transition) -> CommitResult`. No
`record_command_result`; no `list_open_games`/`GameSummary` (P4).

**Async design:** RPITIT with explicit `+ Send` future bounds — the
desugared form of async-fn-in-trait that states auto-trait bounds for
public traits. The workspace has no async runtime dependency, so neither
`async-trait` nor any runtime crate was added (AGENTS.md dependency
rule). Consequences: every future is `Send` (required by real
runtime-backed adapters in M3.2+); the trait is **not object-safe** —
adapters are used generically (`impl GameRepository` /
`Arc<R> where R: GameRepository`), never as `dyn GameRepository`.

**Transaction ownership (§14A D-9):** `commit_transition` is documented
and shaped so the repository owns the complete §8.2 sequence — idempotency
lookups, row lock, membership/lifecycle/legality/turn/expected-version
checks **against locked rows**, candidate transition computed inside the
transaction, atomic persistence of transition + move rows + command
record + ack + resulting version + notification intent, committed before
caller-visible publication. `Transition` carries only `{ actor, command,
payload_hash }` — no caller-supplied candidate state; the repository
re-derives the canonical payload hash and fails closed on mismatch
(§7.3a, D-10). `create_game` owns the whole §8.8 transaction (game row,
creator seat, `create_requests` idempotency record, token digest).

**Types:** `CommitResult::{Committed { version, ack }, Replayed { ack }}`
— the ack version always equals the persisted resulting version (D-6);
accepted no-ops carry the unchanged version. `RepoError::{Rejected
(GameError), Persistence(String)}` — ordinary §10 rejections (incl.
`DUPLICATE_COMMAND`/`STALE_VERSION`/conflicting payload) travel through
`Rejected` unchanged; persistence failures map to `INTERNAL_ERROR`
subcode `persistence` (new `error::persistence()`, retryable). Neither
variant may ever contain a plaintext token: `Transition` is transient and
never stored; the join token inside a `JoinGame` command is verified by
digest and dropped.

### 47.3 Fake repository and tests

`repository/fake.rs` (`#[cfg(test)]`-gated): deterministic in-memory
implementation mirroring the §8.2 orderings exactly (seat/token/lifecycle
checks before version checks; turn before version for `MakeMove`; pending-
offer checks before version). Stores token digests only, `san` derived via
chess-core SAN at the move ply, `result_reason`/encrypted envelope `None`
(documented limitation), transient pending-offer side map, stored command
records with payload hash + ack + resulting version. 31 unit tests cover:
create/load round-trip; digest-only storage and `Debug` redaction;
`(actor, command_id)` idempotency incl. cross-actor scoping and
conflicting-payload rejection; malformed token wire form ⇒ persistence
class; non-mutating commands ⇒ `internal()`; payload-hash mismatch fails
closed with nothing recorded; move commit (version, `MoveAccepted`, SAN,
FEN, move rows); replay of an identical command; stale version; unseated
actor; out-of-turn; malformed/illegal moves; start-requires-Ready and
no-repeat; join flow (seat + `Ready`); indistinguishable join token
failures; rejoin ⇒ `seat_taken`; cancel flow; resign; terminal move
(fool's mate ⇒ `BlackWin`); `load_game` unknown ⇒ `None`;
`load_active_games` excludes Finished and sorts by `game_id`; threefold
claim granted; failed draw claim = accepted no-op without version bump;
draw-offer full cycle; a move clears the pending offer (§5.5); cancel-draw
flow; draw commands require Active; stored command records the resulting
version (D-6 invariant read directly from repository state). The fake is
a **test implementation only** — no PostgreSQL locking, isolation,
atomicity, uniqueness, or restart-durability claim is made or implied.
Two `GameRecord` serde round-trip tests added to
`chess-models/tests/serde.rs` (active and finished variants, incl.
`san: None` and envelope bytes; no-token assertion).

### 47.4 Quality gates (actual results)

- `cargo fmt --all -- --check` — pass (after applying `cargo fmt --all`).
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  — exit 0. The four pre-existing root-manifest warnings (unused
  workspace deps `axum`, `game-server`, `tokio`, `tower`) are cargo
  manifest lints, unrelated to this round, and do not affect the exit
  status; root `Cargo.toml` untouched.
- `cargo test --workspace` — exit 0, all suites green.
- Focused: `cargo test -p chess-models` 16/16 (incl. both new record
  tests, trybuild compile-fail fixtures, dependency-boundary tests
  3/3); `cargo test -p game-server` all suites green (lib 50, incl. the
  31 fake-repository tests; integration suites 8/6/10/12/4 — P3-M2
  regression tests intact).

### 47.5 Scope confirmation

Files changed: `crates/chess-models/src/record.rs` (new),
`crates/chess-models/src/lib.rs`, `crates/chess-models/tests/serde.rs`,
`crates/game-server/src/repository/mod.rs` (new),
`crates/game-server/src/repository/fake.rs` (new),
`crates/game-server/src/lib.rs`, `crates/game-server/src/error.rs`.
No SQLx/PostgreSQL/migrations/file adapter/AES-GCM/Redis; no registry
rewiring, transport, protobuf, or frontend changes; no
`GameSummary`/`ConnectionId`/`record_command_result`; no dependency
changes. **No M3.2+ work started.**

**Round 47 complete. P3-M3.1 delivered; stopped for owner review.**

---

## 48. Round 49 — Owner approval: P3-M3 persistence-contract amendments

*(Section numbering note: this is section 48 and records **Round 49**.
Round 48 was a read-only review round that produced no documentation
record and no repository changes.)*

**Documentation-only round.** Baseline `8341afd` (P3-M3.1 implementation,
2026-12-16). The owner reviewed the P3-M3.1 independent-review findings
and approved two narrowly scoped persistence-contract amendments
(**2026-12-16**). This round records the decisions and aligns the
architecture documentation. **No implementation is authorized by this
round** — not P3-M3.1b, not P3-M3.2, and no other milestone.

### 48.1 Decision A — CreateGame generation and recoverable creation result

Approved direction (owner, 2026-12-16):

1. The **repository** owns generation of the new `GameId` and the
   invitation token during initial creation; the caller must not supply a
   token in `CreateGameRequest`.
2. The repository owns the **complete CreateGame transaction**:
   idempotency lookup, game-ID generation, token generation, token digest
   + encrypted recovery-envelope persistence, game + creator-seat
   persistence, create-request idempotency record, and original
   creation-result recovery.
3. A same-key, same-payload retry returns the **original** game identity
   **and original invitation-token value**, including after process
   restart; a same-key, different-payload retry ⇒ `DUPLICATE_COMMAND`.
4. The plaintext token may exist only in transient application memory and
   the token-bearing creation result/acknowledgement — never in durable
   storage, `GameRecord`, logs, or snapshots/events.
5. The existing encrypted-envelope contract (AES-256-GCM layout, AAD
   binding, key-version, fail-closed key lifecycle) and hash-only
   verification remain in force; missing or invalid recovery-key
   configuration **fails closed** — no substitute key, no re-issued
   retry token, no silent non-recoverable fallback.

**API boundary:** `create_game` returns a recoverable
**`CreatedGame { record: GameRecord, invitation_token: InvitationToken }`**
— a repository-boundary type owned by the game-server repository module;
both fields are `chess-models` types; the repository public API does not
depend on `registry::CommandAck` (the registry maps `CreatedGame` →
`CommandAck::GameCreated`); the token-bearing result derives no
persistence serialization.

### 48.2 Decision B — Pending draw offers are durable authoritative state

Approved direction (owner, 2026-12-16) — **Option A: persist pending
draw offers**:

1. A pending draw offer is authoritative game state; it survives server
   restart and is reconstructed **identically** by `load_game` and
   `load_active_games`; it remains part of the authoritative snapshot.
2. Existing offer creation/cancellation/acceptance/rejection/termination
   version semantics are unchanged; restart must not silently clear the
   offer or invent a new game transition/version.
3. Representation: nullable PostgreSQL `games` columns
   `pending_draw_offer_player_id UUID NULL` +
   `pending_draw_offer_created_at_version BIGINT NULL` with a
   both-or-neither `CHECK`, plus a composite foreign key to
   `game_players (game_id, player_id)` (offerer is always a seated
   player); `GameRecord` gains
   `pending_draw_offer: Option<PendingDrawOffer>`; `created_at_version`
   is the game version immediately **before** the offer-creation bump
   (fake-repository parity).
4. The pending-offer pair is persisted **atomically with the game version
   and the accepted command result**; clearing occurs in the same
   transaction as cancellation, decline, acceptance, offer-clearing
   moves, resignation/termination, and any other transition specified by
   the authoritative lifecycle/draw-offer contract.
5. The file adapter must represent the same state when implemented.

### 48.3 Documentation updates (this round)

- **ADR-0005 → rev. 4** (`docs/architecture/decisions/0005-persistence.
  md`): full rev. 3 history preserved; new **§11** (CreateGame generation
  and recoverable creation result) and **§12** (pending draw-offer
  persistence); §1 trait sketch updated to
  `create_game(...) -> Result<CreatedGame, RepoError>`; acceptance and
  failure-test requirements added; owner approval date recorded as
  **2026-12-16**.
- **multiplayer.md → rev. 10**: §5.5 rule 10 (durable authoritative
  draw-offer state); §6.2 durability note; §7.2 repository API
  (`CreatedGame`); §7.3 `games` DDL (pending-offer columns, pair `CHECK`,
  composite-FK comment); §7.4 invariant row; §7.5 non-replay +
  reconstruction requirements; §7.7 load/recovery/corruption guarantees;
  §8.2 step-11 atomic set/clear; §8.8 rev. 4 amendments; §9.6 transient
  token-memory boundary; §14A — D-3/D-5/D-9 amended in place, new
  **D-11**; §15 revision history.
- **implementation-roadmap.md → rev. 10**: dependencies updated to
  ADR-0005 rev. 4 + D-11; P3-M3.1 (commit `8341afd`) marked
  **delivered but not accepted**; new gated stage
  **P3-M3.1b — Contract Conformance Corrections** (scope limited to the
  two approved contract corrections; excludes PostgreSQL/file adapters,
  migrations, registry rewiring, transport, and new dependencies); M3.2
  schema reference updated to the rev. 10 §7.3 schema and gated on M3.1b
  review; P3-M3 scope/acceptance/dependencies/real-PG matrix updated.
- Consistency sweep: stale **live** ADR-0005 revision references updated
  — `overview.md` §8.1 heading (rev. 2 → rev. 4), `platform-support.md`
  Redis-exclusion citation (rev. 2 → rev. 4), and
  `decisions/0009-auth-abstraction.md` §3 file-adapter gating citation
  (rev. 2 §3 → rev. 4 §7 — the dev/test-only file-adapter section); the
  live Windows-rename caveat pointer in multiplayer.md §7.7 updated
  (rev. 3 → rev. 4), the stale `game_commands` schema-revision label in
  the §7.4 invariants table updated (rev. 9 → rev. 10), and the two live
  ADR-0005 citations in `prompts/architecture/project-architecture.md`
  and `prompts/backend/game-management.md` updated (rev. 2 → rev. 4;
  citation-only — the adapter layout they describe is unchanged).
  Historical references (review notes, revision histories,
  superseded-layout tables, `PHASE_0_REPORT.md`'s old-section-number
  citation, and the Round 47 record of the delivered
  `create_game(CreateGameRequest) -> GameRecord` signature) are
  intentionally preserved.

### 48.4 Cross-cutting preservation

D-6 (semantic ack replay/version behavior), D-7 (only accepted/processed
commands persisted), D-8 (file-adapter CreateGame idempotency and ordered
writes), D-9 (repository owns the full state-dependent transaction),
D-10 (payload-hash representation/canonicalization), invitation-token
hash-only verification, the AES-256-GCM envelope format/AAD/key-version/
fail-closed lifecycle, existing lifecycle and draw-offer version
semantics, and the existing PostgreSQL isolation/transaction contract are
**unchanged**. No already-approved decision was silently modified; D-3/
D-5/D-9 amendments were presented in this round's owner decision and
approved together with ADR-0005 rev. 4 and D-11.

### 48.5 Scope confirmation

Files changed: `docs/architecture/decisions/0005-persistence.md`,
`docs/architecture/multiplayer.md`,
`docs/architecture/implementation-roadmap.md`,
`docs/architecture/review-notes.md` (this file), plus citation-only
stale-reference fixes in `docs/architecture/overview.md`,
`docs/architecture/platform-support.md`,
`docs/architecture/decisions/0009-auth-abstraction.md`,
`prompts/architecture/project-architecture.md`, and
`prompts/backend/game-management.md` (no decision or status changes).
No Rust source, tests,
Cargo manifests, lockfiles, dependencies, SQL/migration files, `.proto`
files, generated code, CI, or build configuration touched. No
implementation of Decision A or Decision B started. The overall
multiplayer architecture remains **Proposed**; P3-M3.1 remains **not
accepted**; P3-M3.1b and P3-M3.2 remain **unauthorized**.

**Round 49 complete. Stopped for owner review of ADR-0005 rev. 4 and the
documentation changes; a separate implementation authorization will be
required for P3-M3.1b.**

---

## 49. Round 50 — P3-M3 documentation reconciliation after Round 49 (documentation only)

*(Section numbering note: this is section 49 and records **Round 50**;
section 48 records Round 49 — Round 48 was a read-only review round with
no record of its own.)*

Reconciliation of the remaining P3-M3 documentation inconsistencies
identified after Round 49 (commit `974c1cd`) against the authoritative
ADR-0005 rev. 4 / `multiplayer.md` rev. 10 contracts. Documentation
only; no revision bumps — recorded as within-rev. 10 amendments; no
owner decision, schema, or technical contract changed.

### 49.1 Correction A — M3.1b acceptance reconciled with the documented fake-repository limitations (`implementation-roadmap.md`)

Round 49's M3.1b acceptance list included items the in-memory fake
(`crates/game-server/src/repository/fake.rs`, `#[cfg(test)]`-gated,
deterministic, transient) cannot prove, contradicting the Round 47
limitations record (§47.3). Restated:

- M3.1b acceptance is now **fake-only**: repository-generated `GameId` +
  invitation token; same-key/same-payload replay returns the original
  semantic result and original token within the fake's in-memory
  lifetime; `DUPLICATE_COMMAND` on payload mismatch; no plaintext token
  in `GameRecord`/stored representations/logs/snapshots; pending-offer
  persistence + `load_game`/`load_active_games` reconstruction; offerer
  always seated; atomic set/clear with version bump and accepted-command
  record; simulated reload over explicitly shared in-memory backing
  state — **not a restart-durability claim**.
- The durable-adapter evidence moved out of M3.1b: AES-256-GCM envelope
  round-trip + layout validation, AAD/tag verification failures ⇒
  recovery error (never re-issuance), missing/invalid durable-recovery
  key ⇒ fail closed, original-token recovery after an **actual**
  restart, and PostgreSQL/file pending-draw-offer persistence tests are
  now M3.2/M3.3 acceptance requirements, integrated end-to-end in M3.5.
- The M3.1b scope's transaction-flow wording changed from "envelope
  persistence" to "digest persistence" (envelope work belongs to the
  durable adapters); exclusions now explicitly include "no encryption
  implementation".
- **Gates unchanged:** M3.1b requires explicit owner authorization
  after Round 49 review; M3.2 is gated on M3.1b review; both remain
  **unauthorized**; M3.1 remains **delivered but not accepted**.

### 49.2 Correction B — superseded token-recovery statement replaced (`multiplayer.md` §14A)

The §14A D-6…D-10 area still carried the pre-rev. 4 statement "No
architecture-level change to the token-recovery contract is proposed",
superseded by ADR-0005 rev. 4 §11. Replaced with a **Round 50
correction** block stating:

- the §9.6/§8.8 cryptographic contract is **unchanged** (256-bit token,
  hash-only verification, AES-256-GCM envelope + key lifecycle via D-5,
  AAD/key-version binding, fail-closed; D-6 forbids persisting
  `GameCreated` acks; D-8's envelope rules are reused by the file
  adapter);
- the **repository API and recovery responsibility changed** (ADR-0005
  rev. 4 §11, D-9 amended in place): `create_game` returns
  `CreatedGame { record, invitation_token }` (repository-boundary type —
  no `registry::CommandAck` dependency, no persistence serialization of
  the token-bearing result); a same-key/same-payload retry recovers the
  original result **and original token**, including after restart; the
  registry maps it to the external `GameCreated` — explicitly **not
  merely a clarification of the cryptographic contract**;
- D-6…D-10 remain **approved**, subject only to the in-place
  D-3/D-5/D-9 amendments approved 2026-12-16 together with rev. 4 (of
  D-6…D-10, only D-9 was amended);
- D-11 (durable pending draw-offer, §12) is unaffected.

### 49.3 Correction C — live companion references reconciled to rev. 10

Live authoritative references updated rev. 8/rev. 9 → **rev. 10**:

- `overview.md`: header reconciliation note (rev. 8 **and subsequently
  rev. 10**), companions list, §1 contract line ("rev. 10 controls";
  progression: rev. 8 through Stage 3.0 (rev. 9, 2026-12-15), rev. 9
  through Round 48), §7 cross-reference, §10 decision-index rows
  (ADR-0005 → Approved rev. 3 2026-12-15 round 45 / rev. 4 2026-12-16
  round 49; ADR-0009 → Approved 2026-12-15 rev. 2, ref `0a3ddab` —
  approved in **round 29**, per this file's section 34), approval-status
  paragraph relabeled "(2026-12-14, updated 2026-12-16)", historical
  record tail extended with the Round 49/50 reconciliation sentence and
  the pointer extended to rounds 45, 49–50.
- `decisions/0003-crate-layout.md`: authoritative-contract reference
  (rev. 9 §2 → rev. 10 §2; progression parenthetical extended "Round
  50: rev. 9 → rev. 10 — reference-only" — §2 content is unchanged
  rev. 9 → rev. 10) and the §4 wiring-rules source reference.
- `decisions/0006-protocol-and-auth.md`: companion line → rev. 10 with
  rev. 10/rev. 9 progression entries.
- `decisions/0009-auth-abstraction.md`: companion line → rev. 10 §9
  (normative; §9.6 amended by the Round 49 rev. 4 amendments), §14,
  §14A "D-1…D-11 — all approved, 2026-12-15/16; D-3/D-5/D-9 amended in
  place with ADR-0005 rev. 4" (replacing the stale "not owner-approved"
  wording).

The overview §10 decision-index alignment mirrors the roadmap's ADR
status snapshot (verified accurate against this file); no new approval
status was invented. This index alignment goes slightly beyond the
enumerated correction list and is flagged here as a stale live-reference
correction within Correction C's intent.

Historical references **preserved** (per the round's historical-reference
rule): `overview.md` §10 Stage 2.8/2.9 records; `0003` Context Phase-2
citation; `0005` Phase-2/rev. 3/rev. 9 historical citations; `0006`
Phase-2 note and rev. 4-era history; `0009` rev. 2 note;
`multiplayer.md` §1.3 stage summaries, §14A D-9 history, §15 rev. 8/9
entries; `implementation-roadmap.md` revision-history rows and "Builds
on rev. 9" progression.

### 49.4 Correction D — `created_at_version` wording clarified (`multiplayer.md` §5.5)

§5.5 rule 8's ambiguous "version at which the offer" wording replaced
with: `created_at_version` is the game version **immediately before**
the accepted `OfferDraw` transition incremented the version (the
resulting version is one greater), persisted with the pending offer
(rule 10; ADR-0005 rev. 4 §12, §14A D-11); clearing the offer adds no
version transition beyond the clearing command's normal one. Matches
ADR-0005 §12 and the roadmap rev. 10 history row.

### 49.5 Explicitly preserved

- `multiplayer.md` §12.1 (real-PG test policy) untouched — the roadmap
  real-PG matrix is a superset; §12.1 remains the Stage 3.0 baseline and
  was not weakened.
- The stage-level "Rev. 10 acceptance additions" block (roadmap)
  untouched — stage-level scope, no fake-capability overclaims,
  consistent with rule 8.
- ADR-0005 unchanged (rev. 4 normative text intact); no other ADR
  statuses changed.

### 49.6 Audit

Post-edit greps: no fake AES-GCM/restart-durability claims remain
outside historical records; no ambiguous "version at which the offer"
wording; no superseded "no architecture-level change" statement outside
the Round 50 correction's quoted supersession; no live rev. 8/rev. 9
authoritative references remain (all remaining hits classified
historical); `create_game` caller-supplied-token wording appears only in
divergence/supersession descriptions; M3.1b/M3.2 gates intact and
**unauthorized**; M3.1 remains **not accepted**.

**Round 50 complete. Documentation-only reconciliation; no implementation
authorized; P3-M3 remains stopped before M3.1b.**

---

## 50. Round 52 — P3-M3.1 and P3-M3.1b acceptance (documentation only)

*(Section numbering note: this is section 50 and records **Round 52**;
section 49 records Round 50 — Round 51 was an implementation round for
P3-M3.1b with no review-notes entry of its own.)*

The owner has accepted **P3-M3.1** and **P3-M3.1b** following independent
review of commit `9ec0761d332beaa09774e215697849dbc30e0d3e` (parent
`aab3c62a077ee072eb7cd18e33ff16d077379e1a`, 2026-12-16). Documentation
only; no revision bumps; no owner decision, schema, or technical contract
changed.

### 50.1 Acceptance record

**Commit accepted:** `9ec0761d332beaa09774e215697849dbc30e0d3e` —
`fix: align fake repository with persistence contract` (5 files changed,
625 insertions, 215 deletions).

**P3-M3.1 accepted:** The persistence types and repository abstraction
delivered in commit `8341afd` are now accepted. The two divergences
identified in the Round 49 review have been resolved by the M3.1b
corrections:

- `create_game` now returns `CreatedGame { record, invitation_token }`
  with repository-generated `GameId` and invitation token (ADR-0005
  rev. 4 §11 conformance).
- `GameRecord` now carries the `pending_draw_offer: Option<PendingDrawOffer>`
  field (ADR-0005 rev. 4 §12 / multiplayer.md rev. 10 §5.5 rule 10
  conformance).

**P3-M3.1b accepted:** The contract conformance corrections delivered in
commit `9ec0761` are now accepted. The fake repository:

- generates `GameId` and invitation token inside the create transaction;
- stores only the token digest, with plaintext existing solely in the
  in-memory idempotency row (redacted in all logs and snapshots);
- returns the original record and original token on same-key/same-payload
  replay;
- returns `DUPLICATE_COMMAND` on same-key/different-payload retry;
- persists and reconstructs the pending-draw-offer state through
  `load_game` and `load_active_games`;
- validates the offerer-is-seated invariant;
- encodes atomic pending-offer set/clear semantics with version bumps and
  accepted-command records.

### 50.2 Validation limitation

The **full workspace all-features test run** (`cargo test --workspace
--all-features`) could not complete due to missing system GTK/XDO libraries
required by the `mobile`, `desktop`, and `web` frontend binaries. This is
an **environmental limitation unrelated to the P3-M3.1b changes**, which
touch only `chess-models` and `game-server` backend crates.

**Successful validation runs:**

- `cargo fmt --all --check` → clean.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` →
  clean (only 4 pre-existing root-manifest unused-dependency warnings:
  `axum`, `game-server`, `tokio`, `tower`).
- `cargo test --workspace` → all green (game-server lib: 56 passed).
- `cargo test --all-features -p chess-models -p game-server -p chess-core
  -p chess-protocol` → all green (targeted all-features run for the
  affected backend crates).

The incomplete full-workspace all-features check does **not** undermine the
P3-M3.1b acceptance: the changes are confined to backend crates with no
frontend dependencies, and all targeted backend validation is green.

### 50.3 Explicitly preserved

- **ADR-0005 rev. 4 unchanged** (all normative text intact; no revision
  bump, no technical content changed).
- **multiplayer.md rev. 10 unchanged** (all normative text intact; no
  revision bump, no technical content changed).
- **All approved owner decisions unchanged** (D-1…D-11, ADR-0005 rev. 3
  and rev. 4, ADR-0009 rev. 2 — all remain approved as recorded in
  Rounds 29, 45, and 49).
- **M3.2 and all subsequent milestones remain NOT AUTHORIZED** — PostgreSQL
  adapter, file adapter, registry integration, and integration acceptance
  all require separate owner authorization.
- The overall multiplayer architecture and implementation roadmap remain
  **Proposed** (no status change).

### 50.4 Roadmap updates

`implementation-roadmap.md` updated to record:

- **P3-M3.1** status changed from "NOT accepted" to **accepted** with
  commit SHA `9ec0761d332beaa09774e215697849dbc30e0d3e`.
- **P3-M3.1b** status changed from "NOT authorized" to **accepted** with
  the same commit SHA.
- New **Gate (Round 52)** block added to the P3-M3 section recording the
  owner acceptance and the M3.2 authorization gate.

All M3.2 acceptance requirements and authorization gates preserved
verbatim; no technical contract weakened or altered.

**Round 52 complete. Documentation-only acceptance record; no implementation
authorized beyond the accepted P3-M3.1/P3-M3.1b commits; P3-M3.2 and all
subsequent milestones remain unauthorized.**

---

## 51. Round 55 — P3-M3.2 persistence/outbox contract finalization (documentation only)

*(Section numbering note: this is section 51 and records **Round 55**;
section 50 records Round 52, section 49 records Round 50, and section 48
records Round 49 — see the numbering note in section 50.)*

The owner authorized **finalization of the P3-M3.2 persistence contract and
implementation plan**, and approved five decisions. **Documentation only.**
No Rust source, no migrations, no dependencies, no `.proto` changes, and no
application behavior changed.

### 51.1 Baseline verified

Branch `main`, HEAD `a9e86452aa9653823d80739ac68c5b67bbcbe50a`
(`docs: finalize persistence milestone authorization gates`), working tree
clean and in sync with `origin/main`. This matches the previously reviewed
baseline exactly, so no stop-and-report was required. Repository inspection
confirmed the current document revisions actually in the tree — ADR-0005
**rev. 4**, `multiplayer.md` **rev. 10**, roadmap **rev. 10** — rather than
assuming the previous report's numbers, and confirmed `crates/game-server`
contains no `migrations/` directory and no SQL driver, AES-GCM, or `serde`
dependency today.

### 51.2 Owner decisions recorded (exact outcomes)

| Decision | Owner-approved outcome | Where recorded |
|---|---|---|
| **OD-1** | **Option A — transactional outbox**: the game transition and its notification intent commit **atomically in one PostgreSQL transaction** | ADR-0005 **rev. 5 §13**; `multiplayer.md` rev. 11 §7.2/§7.3/§7.3d/§14A **D-12** |
| **AM-1** | **Preserve strict terminal-event-before-authoritative-snapshot ordering** | `multiplayer.md` rev. 11 §6.4/§7.3d/§7.4/§8.2 step 11; ADR-0005 rev. 5 §13 |
| **AM-2** | **Approve monotonic snapshot versions; reject stale snapshots** (an approved **amendment**, not a pre-existing rule) | `multiplayer.md` rev. 11 §6.2/§14B |
| **AM-3** | **Withdraw the special version-zero broadcast delivery proposal** | `multiplayer.md` rev. 11 §8.8 step 6/§14B; ADR-0005 rev. 5 §13 |
| **AM-4** | **Approve per-physical-connection initialization boundaries and watermarks** | `multiplayer.md` rev. 11 §6.4/§14B; ADR-0005 rev. 5 §13 |

AM-2 and AM-3 are recorded as **amendments/withdrawals**, not as previously
existing rules. A grep over `docs/` confirmed no pre-existing
`version-zero`/`sentinel` broadcast text remained to delete, so AM-3 is
recorded as a decision against a withdrawn proposal.

### 51.3 Technical blockers resolved (not renamed)

- **Notification intent lost between commit and publish (the OD-1 blocker).**
  Resolved structurally: the intent is an `notification_outbox` row written
  **inside** the owning transaction, so there is no post-commit publish window
  to lose. Option B (post-commit outbox) and Option C (registry-only fan-out)
  are recorded as rejected alternatives in ADR-0005 rev. 5 §13.
- **Terminal event/snapshot ordering (AM-1).** Resolved by an explicit
  serialization argument, not a FIFO assertion: a terminal transition inserts
  two rows in one transaction and workers claim **head-only**, ordered by
  `version ASC, (kind = 'snapshot')::int ASC, id ASC`, with the identical key
  used by the claim, head determination, and tests. The argument is stated
  across pending rows, retries, lease expiry/reclaim, stale workers,
  disconnection, replacement workers, and snapshot initialization.
  R13 process-local locking is preserved and **not** claimed to be
  multi-instance safe.
- **Snapshot regression (AM-2).** Resolved by a monotonic-version client rule:
  a snapshot with a version lower than the client's applied game version is
  rejected; equal or higher is applied under normal validation; state cannot
  regress. Consistent with event-version handling and reconnect recovery.
- **Version-zero delivery (AM-3).** Resolved by demoting version zero to an
  ordinary outbox row: `create_game` inserts one `version = 0`, `kind = 'event'`
  row atomically, and the invitation token reaches the creator **only** through
  the private `CommandAck::GameCreated`. The broadcast event never carries the
  token, and no special delivery mechanism, sentinel, or exception exists.
- **Multi-device initialization (AM-4).** Resolved by per-physical-connection
  registration, its own serialization boundary, its own watermark, snapshot
  enqueue, then event activation — so a connection cannot observe an event that
  should follow its snapshot before that snapshot is enqueued. A second device
  gets its own boundary and does not reuse the existing device's watermark;
  already-initialized connections are not blocked. The subscription lifetime
  rule is unchanged (removed when the last physical connection disconnects);
  no persistent empty-audience subscriptions.
- **Claim/reclaim fencing (the pause-interleaving blocker).** Resolved with a
  concrete protocol and an explicit interleaving analysis: PostgreSQL enforces
  mutual exclusion and token fencing; the process-local per-game lock makes the
  in-memory registry a safe cache. Worker A, paused before its registry update
  and resumed after worker B reclaims with token B, cannot overwrite newer
  registry state or enqueue stale work, because its token no longer matches.
- **M3.2/P3-M4 boundary (the pretend-completion blocker).** Resolved by an
  explicit completion boundary: a row is dispatched only when every eligible
  physical connection has reported a **terminal** `Written` or `Disconnected`
  completion — never merely because an in-memory queue accepted the message.
  M3.2 owns the transport-neutral channel abstraction and coordination; P3-M4
  owns the WebSocket writer task, socket writes, completion callbacks,
  connection lifecycle, and transport-level ordering enforcement. M3.2 is
  implementable and testable without pretending socket write completion exists.
- **Lease/clock semantics (the equality-gap blocker).** Resolved with a
  two-statement claim (a locking CTE before the outer projection, so
  `clock_timestamp()` is sampled **after** the row lock under READ COMMITTED,
  with EPQ re-read) and complementary claim/mark expiry predicates with **no
  equality gap** (equality ⇒ reclaim succeeds, mark fails). Real-PostgreSQL
  tests are required, not a simulated in-memory approximation.
- **Empty recipient set.** Resolved without loss: an empty eligible set marks
  the row dispatched without delivery, and the next connection's snapshot
  initialization carries the authoritative state. Durable intent does **not**
  claim client receipt, and retries may duplicate delivery — client
  deduplication and snapshot recovery restore correctness.

### 51.4 Documents updated

- **`docs/architecture/plans/p3-m3.2-postgres-outbox.md`** — new. The finalized
  P3-M3.2 contract and implementation plan, covering all sixteen required
  acceptance items (baseline, exact document revisions, architecture and
  module boundaries, final outbox schema, exact transaction algorithm,
  claim/reclaim/fencing/lease protocol, notification completion semantics,
  per-connection initialization and ordering, multi-connection and reconnect
  behavior, error/retry classification, PostgreSQL integration and CI,
  migration and operational security, stages **M1–M9** with dependencies, the
  unit/integration/concurrency/crash-window/real-PG test matrix, explicit
  exclusions, and the remaining **IC-1…IC-14** implementation choices).
- **`multiplayer.md` → rev. 11.** Status/Date headers; §6.2 AM-2 snapshot rule;
  §6.4 per-connection initialization (AM-4) and ordering (AM-1); §7.2
  notification intent as outbox rows; §7.3 `notification_outbox` DDL +
  `idx_outbox_head`; new **§7.3d**; §7.4 outbox invariants; §8.2 steps 11/13;
  §8.8 step 6 + the version-zero note; §14A **D-9** rev. 11 amendment and new
  **D-12**; new **§14B**; §15 rev. 11 revision-history entry.
- **ADR-0005 → rev. 5.** Status/Date; a rev. 5 amendments block; §1 and §2
  amended to carry the intent as outbox rows (six tables, not five); §2
  enforcement model; §10 rev. 5 acceptance items; new **§13**; §12 DDL
  reference updated to rev. 11; revision-history rev. 5 entry.
- **`implementation-roadmap.md` → rev. 11.** Status header; new **Gate
  (Round 55)**; P3-M3 scope (six tables, outbox insertion, publish wording),
  dependencies (ADR-0005 rev. 5, D-12, AM-1…AM-4), the real-PG test list,
  the **re-scoped M3.2 entry** with its own gate, the **P3-M4 boundary note**
  and dependencies, and the cross-phase approval snapshot and ADR status list.
- **`overview.md`** — §10 decision index and approval-status paragraph aligned
  with ADR-0005 rev. 5 / multiplayer.md rev. 11 / D-12 / §14B and Round 55.

### 51.5 Explicitly preserved

- **All previously approved owner decisions unchanged** (D-1…D-11, ADR-0005
  rev. 3/rev. 4, ADR-0009 rev. 2, owner decisions #1–#7).
- **Accepted M3.1/M3.1b implementation boundaries unchanged** — no re-opening,
  no re-scoping of the accepted commits `8341afd` and `9ec0761`.
- **P3-M4 and later milestone boundaries intact**; M3.3/M3.4/M3.5 scope
  unchanged.
- All prior technical corrections retained: head-only ordering with no
  `SKIP LOCKED`; claim-token fencing; subscription dropped at last disconnect;
  per-connection watermark; recipient-set recomputation at enqueue; terminal
  `MoveApplied` → `Snapshot` ordering; version-zero and token confidentiality;
  CreateGame token recovery + the AES-256-GCM envelope with AAD and
  fail-closed keys; durable pending-draw-offer reconstruction; UCI-authoritative
  history with SAN regeneration; payload hash before idempotency lookup;
  constraint-specific `23505` recovery with `40P01`/`40001`; ambiguous-commit
  recovery; checked numeric/timestamp conversions; no pagination API unless
  separately approved.
- The overall multiplayer architecture, ADRs, and roadmap remain **Proposed**.

### 51.6 Checks actually performed (documentation checks, not code tests)

- Baseline verification (`git status`, `git log`, `git rev-parse`, remote
  tracking, stash) — clean and matching `a9e8645`.
- Repository inspection of `crates/game-server/src/{registry,repository}`,
  `crates/chess-protocol/proto/chess/v1/chess.proto`, `Cargo.toml` manifests,
  and `.github/workflows/ci.yml` to confirm the documentation matches the tree.
- Cross-document consistency greps for stale `rev. 10`/`rev. 4` live
  references, "five tables", "in-transaction marker", and obsolete
  version-zero/sentinel wording.
- **No code tests were run and none are claimed.** No Rust source, migration,
  dependency, protobuf, or CI file was modified, so `cargo fmt`, `cargo
  clippy`, and `cargo test` are **not** part of this round's evidence and are
  deferred to the authorized M3.2 implementation.

### 51.7 Remaining open items

- **IC-1…IC-14** implementation choices remain open (SQLSTATE/constraint-name
  surface, CI PostgreSQL job, AES-GCM crate, async-trait style, runtime, retry
  bound/backoff, migration mechanism, key provisioning, barrier wait bound,
  `attempts` alert threshold, `claim_owner` format, partial-index adoption,
  worker count, in-memory vs DB-backed enqueue gate). **IC-1 gates the P3-M4
  design.** These are implementation choices, not owner decisions.
- The durable-recovery AES-256-GCM envelope and original-token recovery across
  a **real** restart remain durable-adapter acceptance evidence for M3.2/M3.3
  (unchanged from Round 50).

**Round 55 complete. Documentation and plan finalization only: P3-M3.2
implementation remains unauthorized pending the owner's review and approval of
the finalized contract and implementation plan.**

---

## 52. Round 56 (2026-12-19) — P3-M3.2 contract corrections (documentation only)

> Numbering convention (carried from §50): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, **§52 = Round 56**.

### 52.1 Scope and baseline

- Baseline verified before editing: `git fetch origin`; `git status -sb` →
  `## main...origin/main` (clean); `HEAD` == `origin/main` ==
  `6aca5794944510812a9cd27b6787a28054b3b175`; no stashes. No divergence
  requiring a stop-and-report.
- Documentation only. Five **contract-detail** corrections to the Round 55
  P3-M3.2 outbox design, made before implementation starts.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. AM-1's **decision text is unchanged**; its
  **application is strengthened** (the ordering now also holds per connection).
- Recorded as an **in-revision reconciliation** ("Round 56 correction,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50 precedent ("Round 50 reconciliation,
  2026-12-16 — within rev. 10"). **No revision bumps.**
- Rationale for not requiring a new owner decision: the completion-barrier rule
  was never an owner decision — it was a Round 55 *contract detail* recorded in
  plan §7.2 and ADR-0005 §13. Changing "≥1 terminal" to "all eligible terminal"
  therefore changes no owner-approved outcome.

### 52.2 R56-1 — completion barrier corrected

- **Defect.** The Round 55 rule "mark dispatched only when **≥1** per-connection
  completion is terminal (`Written`/`Disconnected`)" is too weak. With ≥2
  eligible connections, one `Written` and one `Disconnected`/`Failed` could mark
  the row dispatched while an eligible connection never received the
  notification.
- **Correction.** Mark dispatched **iff** the eligible set is empty, **or** every
  eligible connection is terminal (`Written`/`Disconnected`) **and none is
  `Failed`**.
- Per-connection outcome state machine: `Pending` → `Written` (**terminal
  success**); `Disconnected` (**terminal** — valid only because reconnect
  establishes a fresh authoritative snapshot at version ≥ V); `Failed`
  (**non-terminal, retryable while the connection remains registered, and it
  blocks the mark**).
- The eligible set is **recomputed under the per-game lock at dispatch** as
  `E = { c : c registered AND W_c < V }`, and is a **fixed set captured at that
  critical section**: a connection registering later cannot extend an in-flight
  row's recipient set.
- **No partial-success mark.** Any `Failed` leaves the row undispatched,
  reclaimable after lease expiry, and retried with a recomputed recipient set.
- **Withdrawn Round 55 claim:** "`Failed`-only with no written peers is
  recoverable by client gap detection." Gap detection fires only when a later
  message arrives; with no later message the client never learns. **Retry is the
  primary recovery mechanism.**
- **Liveness trade-off (explicit):** a persistently `Failed` connection blocks
  that game's whole outbox head (head-only claim ⇒ later versions wait).
  Correctness preferred over liveness. Bounded by P3-M4 `send_timeout` /
  half-open detection closing the connection; observable via `attempts` and
  `claim_expires_at` (IC-10). **M3.2 test doubles must support a "stuck" mode.**
- Interleavings covered: (1) both `Written` ⇒ mark; (2) `Written` +
  `Disconnected` ⇒ mark, device recovers by reconnect + fresh snapshot;
  (3) `Written` + `Failed` ⇒ no mark, retry (A excluded via its recorded
  completion, B retried); (4) all `Failed` ⇒ no mark, retry; (5) disconnect
  during aggregation ⇒ pending handles resolve exactly once `Disconnected`,
  barrier may succeed; (6) new device registers while the row is in flight ⇒
  before recompute (`W_c < V`, included) or after (own snapshot ≥ V, excluded,
  subsumed) — the recompute is sole authority; (7) retry duplicate to a
  succeeded connection ⇒ idempotent under AM-2.
- IC-9 barrier wait bound: expiry resolves outstanding handles `Failed` and
  aborts the cycle **without marking**. A dropped `oneshot::Sender` resolves
  `Disconnected`.
- AM-2 client dedup on retry duplicates: event `V <= last_applied_version` ⇒
  discard; snapshot `V >= last_applied_version` ⇒ re-apply idempotently;
  `V < last_applied_version` ⇒ discard stale.
- New invariant: **at most one queued message per (outbox row, connection)**; a
  retry installs a fresh message + fresh handle at the same queue position,
  before any successor.

### 52.3 R56-2 — claim-token fencing proof repaired

- **Defect.** Round 55 claimed "a stale worker enqueues nothing stale because the
  registry write happens after the mark would have succeeded only for the lease
  holder." A registry write **preceding** the mark cannot be prevented by a
  failed mark. Round 55 also omitted the `RETURNING` clause on the claim `UPDATE`
  while its §6.2 fenced on `claim_token = $my_token`.
- **Correction.** The claim `UPDATE` returns `RETURNING id, claim_token,
  claim_expires_at`; the worker holds that token for the whole dispatch.
- **Corrected 7-step protocol:**
  1. acquire the process-local per-game lock (`L_game`);
  2. claim the row — two-statement transaction, post-lock `clock_timestamp()`,
     token rotation, `RETURNING`; **0 rows ⇒ release `L_game`, back off, touch
     neither registry nor mark**;
  3. **claim-token validation read-back** — plain non-locking
     `SELECT claim_token, claim_expires_at FROM notification_outbox WHERE id =
     $1`; accept iff the token equals the step-2 token, `dispatched_at IS NULL`,
     and `claim_expires_at > clock_timestamp()`. **Before any registry mutation
     or enqueue.** Reject ⇒ release `L_game`, enqueue nothing.
  4. registry update + enqueue **in the same `L_game` critical section** as the
     step-3 validation (lock order `L_game` → channel mutex);
  5. release `L_game`;
  6. await per-connection completions with **no lock held**;
  7. final fenced `mark dispatched`.
- **Explicit statement:** the enqueue is authorized by the **step-3 token
  validation plus `L_game` serialization, not by the mark**. A failed mark does
  not retroactively invalidate an enqueue; duplicate delivery is idempotent under
  AM-2.
- **Guarantee layering (stated in the plan and mirrored in ADR-0005 §13 /
  multiplayer.md §7.3d):**
  - *PostgreSQL-enforced:* row lock + lease predicate, token rotation, mark
    fencing.
  - *Process-local `L_game`:* registry mutation, recipient recompute, enqueue,
    registration, disconnect — the in-memory registry is a safe cache **only**
    under this lock.
  - *Not multi-instance:* ordering of enqueues across processes.
- **Residual cross-process window:** a remote reclaim landing between step 3 and
  step 4 ⇒ the step-7 mark fails, no stale completion is recorded, and the
  earlier enqueue is a duplicate. Per-connection ordering is unaffected because
  a connection's channel is owned and written by exactly one process.
- **Crash windows:** intent committed but unclaimed (undispatched, reclaimable);
  enqueued but unmarked (re-claimed, re-enqueued, duplicate tolerated).

### 52.4 R56-3 — `W_c` is the *delivered* watermark

- **Defect.** Defining `W_c` by *applied* version would exclude a connection
  already `Written` for a terminal version's **event** row (`W_c = V`) from that
  same version's **snapshot** row — it would apply the terminal event but never
  receive the authoritative snapshot carrying `result` (§4.4 / §6.4).
- **Correction.** `W_c` is the highest version `v` such that the connection has a
  terminal completion for **every** outbox row of version ≤ `v`. For a terminal
  version with two rows, `W_c` advances past `V` only after **both** are
  terminally completed.
- Recorded as a **clarification inside existing decisions** (AM-1 / AM-4), **not**
  a new owner decision.
- Also adopted: a connection with a recorded terminal completion for the row
  being dispatched is excluded from that row's retry set (an optimization over
  "duplicates tolerated", which also keeps the per-connection ordering invariant
  trivially true).

### 52.5 R56-4 — per-connection ordering proof and delivery contract

- **Two arguments, both required** (Round 55 gave only the first):
  - *(a) outbox-row ordering* — insertion order + head-only claim (the existing
    §6.3 argument);
  - *(b) per-connection ordering* — FIFO channel owned by one process, messages
    enqueued under `L_game` in claim order; the snapshot message is **not even
    created** for a connection until the event row's outcome is terminal for
    every eligible connection; the delivered watermark keeps a `Written`
    connection eligible for the same-version snapshot row.
- **Key invariant (verbatim):** *no later snapshot may be written on a
  connection while an earlier terminal event for that connection is
  unresolved.* Enforced by (a) head-only claim, (b) the corrected barrier, and
  (c) the writer halting that connection's queue on failure.
- **Per-connection delivery contract (normative):** strictly FIFO, **one message
  at a time**; every completion handle resolved **exactly once**; success ⇒
  `Written`, drain continues; failure ⇒ resolve `Failed` and **stop processing
  that connection** (no further message taken or written), connection remains
  registered; later queued messages **held**; close / client disconnect / writer
  termination ⇒ every pending handle resolved **exactly once `Disconnected`**;
  a retry installs a **fresh message + fresh handle at the same queue position,
  before any successor** (the tail is normally empty under head-only claim; the
  rule is stated generally).
- **Six-case ordering test matrix** added to the plan's test matrix (plan §8.3
  and §14), covering both terminal-outcome combinations, the new-device
  registration race, and the retry-duplicate case.

### 52.6 R56-4 (boundary) — M3.2 ↔ P3-M4 reconciliation

- **M3.2 owns:** durable notification intent; durable claim/reclaim with
  fencing, lease, and the claim-token read-back validation; per-connection FIFO
  channels; recipient recomputation and completion aggregation implementing the
  all-eligible-terminal barrier; the delivered-watermark definition; the
  `NotificationSink` **trait** plus the `Completion` enum and test doubles
  (including a "stuck" mode); per-connection initialization and watermarks
  (AM-4); and the persistence / concurrency / real-PostgreSQL tests.
- **P3-M4 owns:** real socket writes and completion callbacks; the WebSocket
  writer task; send timeout; half-open detection; connection lifecycle; and
  transport-level ordering enforcement. P3-M4 supplies the real sink behind the
  **same** trait, with the **same** `Completion` enum and the **same** barrier
  rule — no duplication on either side.
- An M3.2 `Written` outcome is a **test-double outcome** modelling socket-write
  completion: barrier semantics are fully validated with **no transport**.
- The boundary is unchanged from Round 55; it is now stated exhaustively so
  neither side can skip or duplicate the other's work.

### 52.7 R56-5 — the outbox is not an event log

- The outbox is a durable **notification-delivery coordination** mechanism
  storing delivery and recovery payloads. It is **not** the canonical chess-game
  history and **not** event-sourcing.
- Canonical reconstruction remains `games` + `game_moves` + `initial_fen`
  (multiplayer.md §7.5).
- The outbox is **keyed by delivery state** (`dispatched_at`, `claimed_at`,
  `claim_owner`, `claim_token`, `claim_expires_at`), not by an append-only event
  sequence; it holds at most one event row and one snapshot row per version; and
  **no replay-from-outbox recovery path exists**.
- The wording "no durable event payloads are stored" was **avoided**: event
  payloads *are* stored, as delivery records.
- multiplayer.md §6.5 gained an explicit clarification block; §6.5 point 1's
  reference to "§8.2 step 12" was corrected — the intent is inserted **inside**
  the transition transaction (step 11), with in-memory state advancing at step
  13. (multiplayer.md line 279's "(§8.2 step 12)" was checked and is accurate
  as-is: step 12 is `COMMIT`, so the in-memory-advances-after-commit statement
  there is unchanged.)

### 52.8 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header; §2.4 (new,
  Round 56 recording conventions); §3.1 protocol;
  §3.2 boundary table; lock-order table; §3.3 completion model; §3.4 writer
  contract; §6.1; §6.2; §6.3; §7.1; §7.2; §7.3; §8.1; §8.3; §9.1/§9.2; §10;
  §14; §15.
- `docs/architecture/multiplayer.md` — header; §6.4 (initialization, ordering,
  delivery contract); §6.5 (outbox clarification); §7.3d (delivery, non-claims);
  §7.4 (two invariant rows); §14A D-12; §14B AM-1 note; §15 revision history.
- `docs/architecture/decisions/0005-persistence.md` — header/status; Round 56
  corrections note in the header block; §13 (fencing protocol, completion
  boundary, delivery contract, ordering, boundary, outbox clarification);
  revision history.
- `docs/architecture/implementation-roadmap.md` — status block; P3 phase
  header; P3-M3 **Gate (Round 56)**; M3.2 scope and gate; P3-M4 boundary notes;
  revision history row.
- `docs/architecture/review-notes.md` — this §52 entry.

### 52.9 Verification performed

- Consistency greps over the touched files for stale Round 55 wording
  (`at least one terminal`, `≥1`, `Failed-only`, `no written peers`,
  `no durable event`, `game_events`, `SKIP LOCKED`, `step 12`, `§2.4`).
- Cross-check of §8.2 step numbering (step 11 = single-transaction persist,
  step 12 = `COMMIT`, step 13 = post-commit in-memory update) against every new
  reference.
- Confirmation that no owner decision text changed: OD-1, AM-1…AM-4, D-1…D-12
  verified unchanged; AM-1's application extended without editing its decision.

### 52.10 Remaining open items

- **IC-1…IC-14** remain open (SQLSTATE/constraint-name surface, CI PostgreSQL
  job, AES-GCM crate, async-trait style, runtime, retry bound/backoff, migration
  mechanism, key provisioning, barrier wait bound, `attempts` alert threshold,
  `claim_owner` format, partial-index adoption, worker count, in-memory vs
  DB-backed enqueue gate). **IC-1 gates the P3-M4 design.** Implementation
  choices, not owner decisions.
- The delivered-watermark definition is a clarification; if the owner considers
  it a change to AM-1 or AM-4 semantics, it should be re-approved as a new
  amendment. It is recorded here as within the existing decisions.
- Durable-adapter evidence (AES-256-GCM envelope round-trip/layout validation,
  AAD/tag verification failures, fail-closed recovery-key configuration,
  original-token recovery after an **actual** restart, PostgreSQL and file
  pending-draw-offer persistence) remains M3.2/M3.3 acceptance evidence
  (unchanged from Round 50).

**Round 56 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. P3-M3.2 implementation remains
unauthorized pending the owner's review and approval of the corrected contract
and implementation plan.**

## 53. Round 57 (2026-12-19) — P3-M3.2 outbox queue and retry consistency corrections (documentation only)

> Numbering convention (carried from §52): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, §52 = Round 56, **§53 = Round 57**.

### 53.1 Scope and baseline

- Baseline verified before editing: `git fetch origin`; `git status -sb` →
  `## main...origin/main` (clean); `HEAD` == `origin/main` ==
  `ae2fee386972423d57236dd5a11a2ac8ffc8c593` (Round 56 commit); no stashes. No
  divergence requiring a stop-and-report.
- Documentation only. Two **contract-detail** corrections to the Round 56
  channel-drain and retry design, made before implementation starts.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. AM-2's **decision text is unchanged**; its
  **application is strengthened** (duplicate-tolerant retry is the sole recovery
  path; the client-side AM-2 version rule is the only deduplication mechanism).
- Recorded as an **in-revision reconciliation** ("Round 57 correction,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50 and Round 56 precedent. **No revision
  bumps.**
- Rationale for not requiring a new owner decision: the channel-drain interface
  and the retry-eligibility rule were never owner decisions — they were Round 55/
  56 *contract details* recorded in plan §3.3/§3.4/§7.3 and ADR-0005 §13.
  Replacing `take_all` with `take_one`/`resolve_all` and withdrawing the
  "exclude an already-delivered row" rule therefore changes no owner-approved
  outcome.

### 53.2 R57-1 — channel drain interface and writer contract made exact

- **Defect.** The Round 56 contract described the writer draining the queue and
  used a `take_all`-style batch operation, which contradicted the "later
  messages stay queued and unresolved" invariant: `take_all` removes *every*
  queued message at once, so a failure could not leave the successors queued and
  unresolved while the in-flight message is held. The interface was also left
  unspecified (no named operations), so the per-connection writer contract was
  under-determined.
- **Correction.** The `NotificationSink` per-connection channel exposes exactly
  three synchronous operations:
  - `push(msg, done)` — append to the tail under `L_game` (the sole enqueue
    path; under head-only claim the queue is provably empty at retry time, so no
    `push_front` is added).
  - `take_one() -> Option<(OutboxMessage, oneshot::Sender<Completion>)>` — the
    writer takes **exactly one** message, holding **no lock**.
  - `resolve_all(completion)` — resolve **every queued** handle exactly once
    (the in-flight handle is resolved by the writer path, not by `resolve_all`).
  **No `push_front`, no `take_all`.**
- **Nine-item per-connection writer contract (normative):**
  1. `take_one` obtains exactly one message; no lock is held while writing.
  2. The in-flight message is isolated; all remaining queued messages stay
     untouched and unresolved.
  3. Success ⇒ mark `Written`, then take the next message.
  4. Failure ⇒ resolve `Failed` and **halt that connection's drain**; the
     connection remains registered.
  5. The halt is **per-connection** and resumes only on a retry install or on
     connection close.
  6. Successor messages stay queued and unresolved while the drain is halted.
  7. A retry lands **ahead of** any successors (provably the sole entry under
     head-only claim, so the general rule is stated defensively).
  8. Disconnect: the critical section removes the channel under `L_game` and
     calls `resolve_all(Disconnected)` for **queued** handles; the **in-flight**
     handle is resolved by the writer path (writer detects close, or drops the
     `Sender` ⇒ `Disconnected`) — the disconnect critical section cannot resolve
     the in-flight handle because the writer owns the `Sender`.
  9. Cancellation / termination resolves the in-flight handle **and** all queued
     handles exactly once.
- This supersedes the loose "halts until the earlier message resolves" wording
  in `multiplayer.md` §6.4/§7.4 and ADR-0005 §13, and replaces the Round 56
  `take_all` wording in plan §3.4.
- **IC-9 barrier wait bound refinement:** on expiry the worker calls
  `resolve_all(Completion::Failed)` (resolving queued handles); an in-flight
  handle held by a stuck writer is resolved when that connection closes; the
  cycle aborts without marking, the row is undispatched and reclaimable.
- Concrete per-connection operation sequences are added to the plan (§8.3a),
  covering: (1) single non-terminal message; (2) single terminal message;
  (3) A `Written` + B `Failed` with duplicate-and-retry; (4) disconnect
  mid-write; (5) writer failure halting with successors held; (6) writer
  cancellation/termination; (7) IC-9 bound expiry.

### 53.3 R57-2 — eligibility is the delivered watermark alone

- **Defect.** The Round 56 rule "a connection with a recorded terminal
  completion for the row being dispatched is excluded from that row's retry set"
  contradicted the delivered-watermark definition: a connection `Written` for a
  terminal version's **event** row has `W_c = V - 1 < V`, so it is *eligible*
  for that version's **snapshot** row — but the exclusion rule removed it from
  the retry set, so it could never receive the snapshot carrying `result`. The
  two rules could not both hold.
- **Correction (Option A — duplicate-tolerant retry).** Eligibility is
  `E = { c : c registered AND W_c < V }` **alone**. There is **no** "exclude an
  already-delivered row" rule. A connection `Written` on the event row but not
  the snapshot has `W_c = V - 1 < V` and **remains in `E`** for both the event
  retry (a duplicate, deduplicated client-side per AM-2 `V <= last_applied_version`)
  and the snapshot row.
- **Ordering is preserved without exclusion:** head-only claim marks the event
  row before the snapshot row becomes claimable, so the event retry and the
  snapshot delivery cannot interleave out of order on a connection. The
  per-connection ordering invariant is enforced by head-only claim, the corrected
  barrier, and the writer halt — **not** by exclusion.
- **Retry enqueues to the whole recomputed `E`** (no skip of connections already
  `Written` on the row being dispatched). Duplicate delivery is idempotent under
  AM-2; this closes the partial-success retry hole without any exclusion rule.
- This withdraws the Round 56 exclusion sentence in §52.4 (R56-3) and the
  exclusion wording in plan §3.3/§7.3, ADR-0005 §13, and the roadmap.
- `multiplayer.md` carried **no** exclusion claim (grep confirmed only unrelated
  clocks/leaderboard lines), so only the writer-drain wording in §6.4/§7.4 needed
  tightening for R57-1.

### 53.4 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 57
  corrections paragraph); §2.5 (new, Round 57 recording conventions); §3.2
  boundary bullet; §3.3 (eligibility, one-queued-message invariant, disconnect
  vs pending completion, IC-9 bound); §3.4 (rewritten — three-op interface,
  nine-item contract); §7.3 (delivered-watermark paragraph); §8.3 (case matrix
  cases 2 and 4); §8.3a (new, per-connection operation sequences); §9.2 (two
  bullets); §14 (test matrix).
- `docs/architecture/decisions/0005-persistence.md` — header/status (Round 57
  note); §13 (eligibility watermark-only; per-connection delivery contract
  R57-1 correction); revision history (Round 57 entry).
- `docs/architecture/multiplayer.md` — header/status + Date (Round 57 note);
  §6.4 (per-connection delivery contract, R57-1 corrected); §7.4 (invariant
  row); revision history (Round 57 entry).
- `docs/architecture/implementation-roadmap.md` — status block (Round 57 note);
  P3-M3 **Gate (Round 57)**; M3.2 scope (R57-1/R57-2 corrections + Round 57
  scope additions) and M3.2 **Gate (Round 57)**; revision history row.
- `docs/architecture/review-notes.md` — this §53 entry.

### 53.5 Verification performed

- Consistency greps over the touched files for stale wording (`take_all`,
  `push_front`, `excluded`, `already delivered`, `already-delivered`,
  `one message at a time`, `earlier message resolves`, `NOT AUTHORIZED`).
  Remaining `take_all` hits are descriptive (the R57-1 replacement text);
  remaining `excluded` hits are correct (registration-protocol `W_c < V`
  semantics, Redis/clock exclusions, the applied-version defect rationale).
- Confirmation that no owner decision text changed: OD-1, AM-1…AM-4, D-1…D-12
  verified unchanged; AM-2's application strengthened without editing its
  decision.
- Confirmation that `multiplayer.md` carried no exclusion claim, so no
  eligibility wording there required withdrawal.

### 53.6 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Round 56). **IC-1 gates the P3-M4
  design.** Implementation choices, not owner decisions.
- The delivered-watermark definition and the duplicate-tolerant retry rule are
  clarifications within AM-1/AM-2/AM-4; if the owner considers either a change to
  an existing decision's semantics, it should be re-approved as a new amendment.
  Recorded here as within the existing decisions.

**Round 57 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. P3-M3.2 implementation remains
unauthorized pending the owner's review and approval of the corrected contract
and implementation plan.**

## 54. Round 58 (2026-12-19) — P3-M3.2 retry-ordering, writer-termination, and wake-up consistency corrections (documentation only)

> Numbering convention (carried from §53): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, §52 = Round 56, §53 = Round 57, **§54 = Round 58**.

### 54.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `5d5493c85ff8eac9f740e88dc988452b3e262f41` (Round 57 commit); working tree
  clean before edits; no divergence requiring a stop-and-report.
- Documentation only. Three **contract-detail** corrections to the Round 56/57
  retry and completion design, made before implementation starts.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. AM-1 and AM-4 **decision texts are
  unchanged**; their **applications are clarified** (R58-1: the ordering
  invariant now rests on the one-outstanding-message invariant; R58-3: the AM-4
  init snapshot is the channel's first frame).
- Recorded as an **in-revision reconciliation** ("Round 58 correction,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50, Round 56, and Round 57 precedent. **No
  revision bumps.**
- Rationale for not requiring a new owner decision: retry ordering,
  disconnection classification, and writer wake-up were never owner decisions —
  they were Round 55/56/57 *contract details* recorded in plan §3.3/§3.4/§7.2
  and ADR-0005 §13. Correcting them therefore changes no owner-approved outcome.

### 54.2 R58-1 — retry ordering made implementable

- **Defect.** The contract said: a failed message is removed from the queue and
  resolved `Failed`; successors remain queued and unresolved; retry uses `push`
  (FIFO append); yet retry "must land ahead of successors". These cannot all be
  true — ordinary `push` appends and can never overtake an already-queued
  successor.
- **Correction (preferred resolution — one-outstanding-message invariant).**
  The production invariant is made explicit and **normative**: **at most one
  outstanding outbox message per `(physical connection, game subscription)`
  channel.** It is enforced by three rules:
  1. **Head-only outbox claim** — a new message for a row already queued under a
     connection does not exist; the queue holds at most one message per
     `(row, connection)`.
  2. **The completion barrier** — a message leaves the queue and its handle
     resolves only at a terminal completion.
  3. **One message per `(row, connection)` per dispatch attempt.**
  The "retry lands ahead of successors" claim is **retracted**. A retry is the
  **sole** entry for its row while the row's earlier message is unresolved or a
  successor is queued, so FIFO `push` is sufficient and no `push_front` is
  added.
- **Concurrent-worker reclaim case.** The only two-message state is the
  overlap where worker A enqueues `msg_A`, its lease expires before completion,
  and worker B reclaims and enqueues the duplicate `msg_B`. This is fenced by
  the §3.1 step-3 claim-token read-back and the §6.2 mark fencing, deduplicated
  per AM-2, and FIFO-safe because the retry is the sole entry.
- **AM-4 init snapshot.** The per-physical-connection init snapshot is the
  channel's **first frame** — it precedes every outbox row message and is not an
  outbox row message — so "retry ahead of successors" never applies to it.
  AM-4's application is *clarified*, not changed.
- **Tests.** The artificial-successor retry sequence (plan §8.3a sequence 5) is
  rewritten to the actual permitted single-entry state; failure, retry,
  duplicate-delivery, and writer-halt tests are retained; a concurrent-worker
  reclaim-overlap concurrency test is added (plan §14).

### 54.3 R58-2 — disconnection and writer termination distinguished

- **Defect.** The contract treated a dropped `oneshot::Sender` as
  `Disconnected`. Sender drop alone proves only that the channel/writer is gone;
  writer cancellation or panic can also drop it, so it cannot prove the physical
  connection was unregistered or disconnected.
- **Correction.** The three cases are defined separately:
  - **Actual physical disconnect:** the connection lifecycle removes the
    connection under `L_game`; pending queued **and** in-flight completion
    handles resolve exactly once as `Disconnected` (queued via `resolve_all`,
    the in-flight handle via the writer observing the close). This is the **only**
    case in which `Disconnected` is a terminal success outcome.
  - **Unexpected writer cancellation or panic while still registered:** resolves
    the in-flight handle **`Failed`** (non-terminal, blocks the mark) and leaves
    queued handles unresolved until the lifecycle — the owner of the writer's
    join handle — either restarts the writer (queued handles retained; drain
    resumes) or removes the connection (all handles resolve `Disconnected`).
  - **Normal writer termination:** the lifecycle performs the registry cleanup
    and the completion sequence above.
- **Coordination guarantees.** No notification is silently lost (wake-up is
  race-free, R58-3); no completion handle resolves twice (lifecycle is the sole
  actor for disconnection classification); a connection cannot remain registered
  after its writer terminated without a defined recovery path (lifecycle
  restart-or-remove); `Disconnected` is terminal only when the
  reconnect/fresh-snapshot contract actually applies.
- The all-eligible-terminal barrier and the `Failed`-blocks-marking rule are
  **unchanged**; no new owner decision.

### 54.4 R58-3 — writer wake-up defined race-free

- **Defect.** The writer is required to resume after a retry installs a new
  message, but the contract did not define how a halted or waiting writer is
  awakened; a lost-wakeup race and undocumented polling were possible.
- **Correction.** `ConnectionChannel` carries two **internal** fields,
  `closed: bool` and `wakeup: Notify` — state guarded by the queue mutex and
  **not a fourth public operation** (the public interface remains exactly
  `push` / `take_one` / `resolve_all`). Normative rules:
  1. `push` enqueues under the queue mutex and then calls `notify_one`.
  2. The writer checks the queue, takes one message when present, and otherwise
     blocks on `wakeup.wait().await` and re-checks on wake.
  3. The close path sets `closed` under the mutex and then calls `notify_one`.
  4. The writer drains until the queue is empty before waiting, so one stored
     permit per notification suffices; there is no lost-wakeup race and a halted
     writer resumes on a retry install.
- Disconnect and cancellation while the writer is waiting follow the R58-2
  lifecycle rules (the writer observes the close flag and resolves in-flight
  `Disconnected` only under the lifecycle path).

### 54.5 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 58
  corrections paragraph); §2.6 (new, Round 58 recording conventions); §3.3
  (one-outstanding-message invariant, disconnect vs writer termination, IC-9
  bound adjustment); §3.4 (interface struct `closed`/`wakeup`, wake-up
  semantics subsection, items 5/7/8/9 rewritten); §7.2 (`Disconnected` arises
  only from the lifecycle); §8.1 (init snapshot is the first frame); §8.3
  (one-outstanding-message bullet); §8.3a (sequences 4/5/6 rewritten); §9.2
  (disconnect and writer-failure bullets); §14 (retry/wake-up unit tests,
  reclaim-overlap test, R58-2 termination tests).
- `docs/architecture/decisions/0005-persistence.md` — header/status + Date
  (Round 58 note); §13 (one-outstanding-message invariant; disconnection vs
  writer termination; writer wake-up); revision history (Round 58 entry).
- `docs/architecture/multiplayer.md` — header/status + Date (Round 58 note);
  §6.4 (per-connection delivery contract, R58-1/R58-2/R58-3 corrected); §7.4
  (invariant rows updated + new disconnection row); revision history (Round 58
  entry).
- `docs/architecture/implementation-roadmap.md` — status block (Round 58 note);
  P3-M3 **Gate (Round 58)**; M3.2 scope (Round 58 scope additions) and M3.2
  **Gate (Round 58)**; revision history row.
- `docs/architecture/review-notes.md` — this §54 entry.

### 54.6 Verification performed

- Consistency greps over the touched files for stale wording (`push_front`,
  `take_all`, `notify`, `Sender` drop, `Disconnected`, `NOT AUTHORIZED`,
  `Round 58`). Remaining hits are descriptive (the retraction text, the
  `resolve_all`/lifecycle rules, and historical Round 55/56/57 entries).
- Confirmation that no owner decision text changed: OD-1, AM-1…AM-4, D-1…D-12
  verified unchanged; AM-1/AM-4 applications clarified without editing their
  decision text.
- Confirmation that the three-operation channel interface is preserved
  (`push`/`take_one`/`resolve_all`) and no fourth public operation was added.

### 54.7 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Round 56/57). **IC-1 gates the
  P3-M4 design.** Implementation choices, not owner decisions.
- The one-outstanding-message invariant, the disconnect/writer-termination
  classification, and the wake-up rules are clarifications within AM-1/AM-4; if
  the owner considers any of them a change to an existing decision's semantics,
  it should be re-approved as a new amendment. Recorded here as within the
  existing decisions.

**Round 58 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. P3-M3.2 implementation remains
unauthorized pending the owner's review and approval of the corrected contract
and implementation plan.**

## 55. Round 59 (2026-12-19) — P3-M3.2 reclaim-overlap failure semantics correction (documentation only)

> Numbering convention (carried from §54): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58,
> **§55 = Round 59**.

### 55.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `4dc63ff417d118f0318f8760026a45ded2b38d83` (Round 58 commit); working tree
  clean before edits; no divergence requiring a stop-and-report.
- Documentation only. One **contract-detail** correction to the Round 56/57/58
  failure design, made before implementation starts.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. AM-1's **decision text is unchanged**; its
  **application is clarified** (the drain continuation preserves strict
  terminal-event-before-snapshot ordering under the reclaim overlap). AM-2's
  application is unchanged (duplicate-tolerant retry remains the sole recovery
  path).
- Recorded as an **in-revision reconciliation** ("Round 59 correction,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50/56/57/58 precedent. **No revision bumps.**
- Rationale for not requiring a new owner decision: the writer's failure
  transition and the invariant wording were never owner decisions — they were
  Round 55/56/57/58 *contract details* recorded in plan §3.3/§3.4/§7.2/§8.3/§14
  and ADR-0005 §13. Correcting them therefore changes no owner-approved outcome.

### 55.2 Defect — the reclaim-overlap failure interleaving was incomplete

- **Interleaving.** (1) Worker A claims outbox row H and enqueues `msg_A`.
  (2) The writer takes `msg_A` — it is now **in flight**. (3) A's lease expires
  before completion. (4) Worker B reclaims H and enqueues the duplicate
  `msg_B`. (5) `msg_A` fails. (6) The Round 58 contract says the writer must
  **halt unconditionally** after `Failed`, leaving `msg_B` queued. (7) The plan
  also says the writer resumes only when a retry installs a new message. But
  `msg_B` **is** already a reclaimed retry, and no worker may enqueue a new
  message for H until a later lease expiry — so `msg_B` is stranded for a full
  lease period with no defined writer behavior.
- **Secondary defect.** The Round 58 claim "the queue is provably empty at
  retry time" is false in this interleaving: a same-row reclaim duplicate may
  already be queued when a retry installs.

### 55.3 Approaches evaluated

- **Option A — process an already-queued reclaim duplicate after failure
  (selected).** The writer, after resolving `Failed`, performs one more
  `take_one()` and compares the taken message's **outbox row identity**
  (`game_id`, `version`, `kind` — fields already carried on `OutboxMessage`;
  the failed message's identity is a writer-local variable). Smallest change:
  no new state, no fourth public operation, no per-row registry; FIFO, the
  one-message-at-a-time drain, and the three-operation channel interface are
  all preserved.
- **Option B — prevent duplicate enqueue while an earlier attempt is
  outstanding (rejected).** Requires a per-channel (or per-row) in-flight
  registry with its own synchronization, a way for the reclaimed worker to wait
  for or reuse the existing completion, and defined behavior when the original
  attempt fails, the original worker disappears, or the lease changes. This
  adds cross-worker coordination the single-instance architecture does not
  otherwise need, and still cannot eliminate the overlap without a
  cross-process guarantee. Rejected as larger than the problem.
- The two approaches were not combined: Option A alone defines the complete
  writer transition.

### 55.4 R59-1 — invariant wording made exact

- "At most one outstanding outbox message" now distinguishes **queued**
  messages from the writer's **in-flight** message.
- **Normal-operation bound:** each `(physical connection, game subscription)`
  channel holds at most one outstanding message.
- **Concurrent-reclaim bound:** the same channel may additionally hold a
  bounded number of **same-row** duplicates (one per reclaiming worker
  overlap). *(This bound is corrected by R60-2 in §56 — the architecture
  enforces **no finite maximum**.)*
- The bound is **per channel** — not per row and not per game. The AM-4 init
  snapshot remains the channel's first frame (AM-4 application unchanged).
- The "queue is provably empty at retry time" claim is corrected: the queue may
  already hold a same-row reclaim duplicate. FIFO and AM-1 strict
  event-before-snapshot ordering are preserved. The exception is not merely
  renamed — the writer's actual behavior is completed (R59-2).

### 55.5 R59-2 — writer drain continuation after `Failed` (selected protocol)

- After resolving `Failed`, the writer takes the next message once via
  `take_one()` and compares its outbox row identity with the failed message's:
  1. **Queue empty** ⇒ the drain halts **effectively**: the writer blocks on
     the R58-3 wake-up notify, the connection stays registered, and the next
     attempt is lease-driven. This is the ordinary failure case, unchanged from
     Round 58.
  2. **Same row identity** ⇒ a permitted same-row reclaim duplicate (the
     R59-1 reclaim bound) ⇒ the writer writes it and continues draining.
  3. **Different row identity** ⇒ a legitimate successor of an already-dispatched
     row ⇒ the writer writes it and continues draining.
  4. **Impermissible successor** (a different row while the failed row is still
     undispatched) **cannot occur** under head-only claim — the comparison is a
     **defensive assertion**; if ever observed, the writer pushes the message
     back via `push()` (append, never reorder) and halts (the Round 58 rule).
- **No later row overtakes the failed row (proof sketch).** Under head-only
  claim, a successor row is claimed only after its predecessor is dispatched;
  the barrier releases only when every eligible connection `c ∈ E` is terminal;
  `Failed` is non-terminal and blocks the mark. Hence a successor message
  queued behind a failed message implies the failed row's **pair aggregate**
  (R59-3) reached `Written` via another attempt. `Disconnected` removes the
  channel entirely, so no successor message can be enqueued to it. No
  overtaking; FIFO and AM-1 preserved. The different-row branch is practically
  unreachable in production and is retained as defensive text.
- **No infinite immediate retry / busy loop.** The writer halts only when the
  queue is empty after `Failed`; each `take_one()` removes one message, so the
  drain terminates or makes progress. The failed message is never retried by
  the writer — its next attempt is lease-driven.
- **Completion-handle outcomes and barrier behavior for both workers.** Every
  handle resolves exactly once. Worker A's failed attempt records `Failed`
  under the row's pair aggregate; worker B's queued duplicate, when written,
  records `Written` for the same `(row, connection)` (R59-3). The barrier
  therefore marks the row when every *other* connection is terminal and the
  aggregate is terminal; a stale worker's mark attempt returns 0 rows (token
  fencing, plan §6.2), so the aggregate is recorded by the surviving worker.
- Both workers' completion handles are resolved exactly once, and a valid
  worker can eventually complete the row: `msg_B` is written and its `Written`
  outcome advances `W_c` and the pair aggregate, so B's barrier can mark H.

### 55.6 R59-3 — per-`(row, connection)` outcome aggregation

- Under the reclaim overlap a single `(row, connection)` may receive several
  completion attempts. The barrier aggregates them deterministically:
  **any attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒
  `Disconnected`; else `Failed`; else `Pending`.**
- `Written` dominates `Disconnected`; `Disconnected` dominates `Failed`. A
  stale worker's `Failed` never overrides a peer's `Written`; a stale worker's
  mark attempt returns 0 rows (token fencing); the writer records each
  resolution's outcome under the message's row identity so the barrier reads
  the aggregate rather than a single attempt. Deduplication remains per AM-2.

### 55.7 Tests and concrete sequences updated (plan §8.3a, §14)

- **Plan §8.3a sequence 5 rewritten:** "Writer failure: drain continuation and
  conditional halt (R58-1/R59-2)" — the ordinary failure case now walks the
  four-branch rule.
- **Plan §8.3a sequence 8 added:** "Reclaim overlap with a failed in-flight
  message (R59-2, R59-3)" — the exact interleaving above: A claims and enqueues
  `msg_A`; writer takes it in flight; A's lease expires; B reclaims and enqueues
  `msg_B`; `msg_A` fails; the writer takes `msg_B`, sees the same row identity,
  writes it; the pair aggregate is `Written`; B's barrier marks H; the snapshot
  row is claimed afterward (no snapshot before the event); handles resolve
  exactly once; A's stale mark returns 0 rows; no busy loop.
- **Plan §8.3 table:** case 4 corrected (retry never overtakes a queued
  same-row duplicate); **case 7 added** (reclaim overlap with failed in-flight
  message).
- **Plan §14 tests:** writer-failure-contract test updated for the drain
  continuation; the "retry is the sole entry" test replaced by "retry never
  overtakes a queued same-row message"; new tests for **per-`(row,
  connection)` pair aggregation** and for **reclaim overlap with a failed
  in-flight message** (deterministic ordering of A's and B's messages; A's
  failure cannot strand B's queued message; no later snapshot overtakes the
  event row; handles resolved exactly once; a stale worker cannot mark the row;
  a valid worker eventually completes the row; no unbounded immediate retry).
  The existing tests for ordinary failure, retry, disconnect, cancellation,
  wake-up, and watermark-only duplicate delivery are retained.

### 55.8 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 59
  corrections paragraph); §2.7 (new, Round 59 recording conventions); §3.3
  (invariant wording, reclaim-overlap drain continuation, no-busy-loop, pair
  aggregation); §3.4 (items 4/5 rewritten, item 7 and the ordering invariant
  updated); §7.2 (pair-aggregation bullet); §8.3 (bullet + invariant updated;
  table case 4 corrected, case 7 added); §8.3a (notation updated; sequence 5
  rewritten; sequence 8 added); §9.2 (writer-failure bullet rewritten); §14
  (test bullets updated and added).
- `docs/architecture/decisions/0005-persistence.md` — header/status + Date
  (Round 59 note); preamble (Round 59 corrections bullet); §13 (invariant
  wording, writer drain-continuation contract, pair-aggregation paragraph);
  revision history (Round 59 entry).
- `docs/architecture/multiplayer.md` — §6.4 (per-connection delivery contract
  corrected with R59-1/R59-2/R59-3); §7.4 (invariant row updated); revision
  history (Round 59 reconciliation entry).
- `docs/architecture/implementation-roadmap.md` — P3-M3 **Gate (Round 59)**;
  M3.2 scope (Round 59 scope additions) and M3.2 **Gate (Round 59)**;
  revision-history row.
- `docs/architecture/review-notes.md` — this §55 entry.

### 55.9 Verification performed

- Consistency greps over the touched files for the stale wording
  (`provably empty`, `sole entry`, `at most one outstanding`, `halts that
  connection`, `writer halts`). Remaining hits are historical, labelled Round
  56/57/58 entries preserved as superseded history, or the new corrected text
  quoting the retracted claim.
- Confirmation that no owner decision text changed: OD-1, AM-1…AM-4, D-1…D-12
  verified unchanged; AM-1/AM-2 applications clarified without editing their
  decision text.
- Confirmation that the three-operation channel interface is preserved
  (`push`/`take_one`/`resolve_all`) — the row-identity comparison uses fields
  already on `OutboxMessage`, so no fourth public operation and no new message
  fields were introduced.

### 55.10 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Round 56/57/58). **IC-1 gates the
  P3-M4 design.** Implementation choices, not owner decisions.
- The drain-continuation rule and the pair-aggregation rule are clarifications
  within AM-1; if the owner considers any of them a change to an existing
  decision's semantics, it should be re-approved as a new amendment. Recorded
  here as within the existing decisions.

**Round 59 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. No implementation was
performed. P3-M3.2 implementation remains unauthorized pending the owner's
review and approval of the corrected contract and implementation plan.**
## 56. Round 60 (2026-12-19) — P3-M3.2 shared completion-aggregation mechanism and reclaim-overlap bound correction (documentation only)

> Numbering convention (carried from §55): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58, §55 =
> Round 59, **§56 = Round 60**.

### 56.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `06fdae94da235ce6b0121b3fb77f48546aba0d1c` (Round 59 commit). **The working
  tree was *not* clean at the start of this round:** it already carried this
  round's earlier edits to `docs/architecture/plans/p3-m3.2-postgres-outbox.md`
  (255 insertions / 37 deletions across 12 hunks), which were verified to be
  the intended partial Round 60 work rather than unrelated divergence. The
  round was therefore continued rather than stopped, and this is recorded here
  for honesty. No other divergence requiring a stop-and-report.
- Documentation only. Two **contract-detail gaps** in the Round 59 design are
  closed before implementation starts.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. AM-1's **decision text and its
  application are unchanged** — the ordering argument is now stated to be
  explicitly *bound-independent*, which strengthens rather than alters it.
  AM-2's application is unchanged. **R13 single-instance / process-local is
  unchanged** — the new mechanism is process-local and makes no multi-instance
  safety claim. The **M3.2 ↔ P3-M4 boundary is unchanged**.
- Recorded as an **in-revision reconciliation** ("Round 60 correction,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50/56/57/58/59 precedent. **No revision bumps.**
- Rationale for not requiring a new owner decision: *how* the aggregation rule
  is implemented, and how large the overlap queue may grow, were never owner
  decisions — they were Round 55–59 *contract details* recorded in plan
  §3.3/§3.4/§7.2/§8.3/§9.2/§14 and ADR-0005 §13. Correcting them therefore
  changes no owner-approved outcome.

### 56.2 Defect 1 — the aggregation rule named no shared mechanism (R60-1)

- **Gap.** Round 59's R59-3 states the rule the barrier must apply — *any
  attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒ `Disconnected`;
  else `Failed`; else `Pending`* — but says nothing about **how independent
  completion receivers share per-`(row, connection)` outcomes**. Each attempt
  resolves through its own `oneshot::Sender<Completion>`, and a oneshot carries
  no history: a stale worker's receiver can observe **only its own `Failed`**,
  which would make the barrier read `Failed` and refuse the mark even though a
  peer attempt reached `Written`. The rule was therefore unimplementable as
  written.
- **Consequence if left unfixed.** Either the barrier blocks on a row that has
  already been delivered, or an implementer invents ad-hoc shared state with no
  specified lifetime, lock order, or cleanup — the classic source of leaks and
  lost-wakeup defects in this contract.

### 56.3 Defect 2 — the reclaim-overlap bound was false (R60-2)

- **Gap.** Round 59's R59-1 said the concurrent-worker reclaim overlap lets a
  channel hold "a **bounded** number of same-row duplicates". No mechanism in
  the contract bounds that number: nothing limits how many times a lease may
  expire while an attempt stays outstanding. A writer stuck on a slow or
  half-open socket simply lets each lease expiry install another same-row
  duplicate, so the count is **unbounded in the worst case**.
- **Secondary gap.** The Round 58/59 ordering argument did not say whether
  correctness *depends* on the bound. If it does, an unbounded queue would be a
  correctness defect; if it does not, the bound is merely operational. The
  contract was silent, leaving the reader to guess.

### 56.4 Approaches evaluated for R60-1

- **Option A — process-local shared completion registry (selected).** A
  `PairCompletionRegistry` owned by the game's outbox dispatcher, keyed by the
  outbox row identity plus the physical connection identity, holding a
  monotone `PairOutcome`. Smallest change consistent with R13: no new
  `OutboxMessage` field, **no schema change** (so OD-1 is untouched), no fourth
  public channel operation, and no durability requirement.
- **Option B — durable / database-coordinated pair state (evaluated,
  rejected).** Persisting per-`(row, connection)` outcomes would require a new
  table or columns (**a schema change, against OD-1**), would raise a
  transaction-ownership question (the writer resolves **outside** any DB
  transaction, so recording it is a second, non-atomic write), would need its
  own retry/replay logic and cleanup, and would multiply writes on the hot path.
  The gain is **zero correctness**: under R13 single-instance the only consumer
  of the aggregate is the in-process barrier, and the durable source of truth is
  already the outbox row plus the claim token. Rejected as larger than the
  problem, mirroring Round 55's Option B/C rejections and Round 59's Option B
  rejection.
- **Option C — leave the barrier to poll the durable row (rejected).** The
  barrier cannot observe other attempts' outcomes from the row alone: the row
  carries no per-connection delivery state. Rejected.
- The options were not combined: Option A alone defines the complete rule.
- **Migration note recorded, not decided:** for the eventual multi-instance
  deployment (a **P4 limitation**, per R13) a durable or distributed
  coordination would replace the registry **behind the same barrier rule**; the
  barrier interface does not change, so no future owner decision is
  pre-committed.

### 56.5 R60-1 — the shared mechanism (selected protocol)

Key and lattice:

```rust
enum PairOutcome { Pending, Failed, Disconnected, Written }

struct PairCompletionRegistry {
    inner: Mutex<HashMap<(GameId, Version, Kind, ConnectionId), PairOutcome>>,
    changed: Notify,
}
```

The key is the outbox row's `UNIQUE (game_id, version, kind)` triple **plus**
the physical connection identity. Seven normative rules were recorded:

1. **Registration.** The claiming worker registers a `Pending` entry for
   **every** `c ∈ E` inside the claim step's `L_game` critical section,
   **before** any `push`, as a **monotone merge that is a no-op over an
   existing entry** — a retry therefore never erases a prior outcome.
2. **Reporting.** Every resolving party calls `record(key, outcome)` under the
   registry mutex **immediately after** resolving its handle, then calls
   `changed.notify_waiters()`. Resolving parties: writer success (`Written`),
   write failure (`Failed`), drain continuation, `resolve_all`, and — per
   R58-2 — the **cancellation-while-registered drop**, which is classified and
   recorded by the **connection lifecycle** that owns the writer join handle
   (a dropped `oneshot::Sender` alone proves only that the channel is gone).
3. **Merge.** The maximum over `Pending < Failed < Disconnected < Written`.
   **Monotone and commutative**, so recording order is irrelevant and a stale
   `Failed` never lowers a peer's `Written`.
4. **Barrier read.** The barrier performs a short mutex read per captured
   `c ∈ E` with **no other lock held**, and waits on `changed` while any
   aggregate is `Pending` (bounded by IC-9). **An absent entry is terminal:**
   unregistered ⇒ `Disconnected` per R58-2; registered ⇒ a peer already marked,
   so cleanup rule 6(a) removed the entry. *Absent + registered + undispatched*
   **never arises** — entries are removed only by mark (⇒ dispatched), by
   disconnect cleanup (⇒ unregistered), or by restart (no live barrier) — and
   this is **asserted in tests**, not relied on as barrier behaviour. Both
   record and cleanup notify, so no wakeup is lost.
5. **Attempt association.** The key is **attempt-agnostic**: per-attempt
   attribution stays in the durable `attempts` field and the claim-token
   history. **No fencing is added on the record path** — the durable fence
   remains the claim token validated at the mark (a stale worker's mark still
   returns 0 rows).
6. **Cleanup.** (a) the marking worker removes that row's entries for **all**
   connections under `L_game` and notifies; (b) the disconnect critical section
   removes the disconnecting connection's entries under `L_game` (a reconnect is
   a new physical identity per AM-4); (c) lease expiry changes nothing;
   (d) cancellation records `Failed` and the entry persists until resolution or
   cleanup; (e) a restart leaves the registry **empty**, with rows undispatched
   and reclaimable — **no durable state required**. A record racing a cleanup may
   re-insert a terminal entry; it is never read and is removed when its row is
   marked — bounded, and no correctness impact.
7. **Lock order.** `L_game` → registry mutex → channel mutex. The registry
   mutex is released **before** any `push` and is a **leaf** on the record path.
   The order is acyclic, and **no lock is held across any await or notify**.

Preserved: the three-operation `ConnectionChannel` interface
(`push` / `take_one` / `resolve_all`) — no `push_front`, no fourth operation;
R57 watermark-only eligibility `E = { c : c registered AND W_c < V }`;
R58-1/R58-2/R58-3; R59-1/R59-2/R59-3; and the claim-token fencing protocol.

### 56.6 R60-2 — the actual reclaim-overlap behaviour

- The architecture enforces **no finite maximum** on same-row duplicates. The
  count equals the number of dispatch attempts made while prior attempts are
  outstanding (the initial claim plus every reclaim), and the worst case is
  **unbounded** — a stuck writer lets each lease expiry install another
  duplicate.
- **Correctness is bound-independent.** Every duplicate is FIFO-appended
  (`push`, append — never reordered), resolved **exactly once**, and merged into
  the pair aggregate by a **monotone, order-independent** merge. Therefore any
  count — including unbounded — yields the same aggregate, the same barrier
  outcome, and the same AM-1 ordering. Exactly **one** registry entry exists per
  `(row, connection)` regardless of attempt count.
- **Bounding is operational only:** lease length and worker count (IC-6), the
  barrier wait bound (IC-9), `attempts` alerting (IC-10), and — in P3-M4 —
  `send_timeout` and half-open detection closing a stuck connection. The
  corrected claim replaced the Round 59 wording wherever it appears.

### 56.7 Tests and concrete sequences updated (plan §8.3a, §8.3, §14)

- **Mechanism tests:** registration precedes `push` under `L_game`; the merge is
  a monotone no-op over an existing entry; record-then-notify ordering; the
  barrier reads with **no other lock held** and cannot deadlock; an absent entry
  is terminal for both causes; the *absent + registered + undispatched*
  invariant is asserted; cleanup notifies on both paths; lock order and the
  record-path leaf are asserted; restart leaves the registry empty.
- **Interleavings added — §8.3 Case A:** a peer's lease expires **before** its
  mark so a stale `Failed` lands after a peer's `Written` record; the barrier
  must read `Written` and mark, not `Failed`. **§8.3 Case B** and the
  concurrent-reporting case: simultaneous `record` calls from both attempts
  produce the same aggregate in either order.
- **Unbounded-duplicate tests:** repeated reclaims with ≥2 / ≥3 / ≥8
  same-row duplicates; disconnect with multiple attempts outstanding; the
  per-connection ordering invariant is now asserted over §8.3 cases 1–10 and
  §8.3a sequences 1–10, **independently of the duplicate count**.
- **Lifecycle tests:** writer cancellation while registered is recorded as
  `Failed` by the connection lifecycle; cleanup on mark; restart/recovery with
  undispatched rows; no stale overwrite; no snapshot overtaking an unresolved
  event.
- **Notation extended** in §8.3a with `reg`, `record`, `mark`, and `clean(c)`,
  and sequences 9–10 added.

### 56.8 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 60
  corrections paragraph); §2.8 (new, Round 60 recording conventions); §3.1
  (registration before `push`, lock order, barrier reads the aggregate); §3.2
  (M3.2 deliverable); §3.3 (invariant wording, enforcement cross-reference,
  **new "Overlap bound (R60-2, normative)"**, R59-3 mechanism pointer, **new
  "Shared pair-completion registry (R60-1, normative)"** block, Option B
  rejected); §3.4 (channel/aggregation items); §6.2 (barrier rule reads the
  registry; **cleanup on mark**); §7.2 (intro and R59-3 bullet); §8.3 (scope
  bullet, invariant cross-reference, **table rows 8/9/10**); §8.3a (notation
  extended; **sequences 9 and 10 added**); §9.2 (three bullets rewritten);
  §14 (test additions and the bound-independent ordering invariant).
- `docs/architecture/decisions/0005-persistence.md` — status block + Date
  (Round 60 note); §13 protocol steps 4/6/7 (registration, registry barrier
  read, cleanup on mark); §13 reclaim-overlap bound corrected (R60-2); §13
  **shared-mechanism block with the seven rules**; §13 **Option B rejected**;
  §13 M3.2 ↔ P3-M4 boundary note; revision history (**Round 60 entry**).
- `docs/architecture/multiplayer.md` — header + Date (Round 60 note); §6.4
  (bound corrected for R60-2; aggregation bullet extended with the R60-1
  mechanism and Option B rejection); §7.3d (delivery protocol: registration,
  registry barrier read, lock order, cleanup on mark); §7.4 (invariant row);
  revision history (**Round 60 reconciliation entry**; Round 59 entry
  annotated).
- `docs/architecture/implementation-roadmap.md` — P3-M3 status block (Round 60
  paragraph); **Gate (Round 60)**; M3.2 scope (Round 60 scope additions) and
  M3.2 **Gate (Round 60)**; revision-history row (Round 59 row annotated).
- `docs/architecture/review-notes.md` — this §56 entry.

### 56.9 Verification performed

- Consistency greps over the touched files for the stale wording (`bounded
  number of same-row`, `bounded number`, `PairCompletionRegistry`, `R60-1`,
  `R60-2`, `pair aggregate`, `at most one outstanding`). Remaining "bounded"
  hits are historical entries labelled Round 59 or the new corrected text
  quoting the superseded claim.
- Confirmation that no owner decision text changed: OD-1, AM-1…AM-4, and
  D-1…D-12 verified unchanged; R13 process-local limitation preserved.
- Confirmation that the three-operation channel interface is preserved — the
  mechanism adds no fourth public operation, no new `OutboxMessage` field, and
  no schema change.
- Confirmation that the lock order `L_game` → registry mutex → channel mutex is
  acyclic and that no lock is held across any await or notify.

### 56.10 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Rounds 56–59). **IC-1 gates the
  P3-M4 design.** Implementation choices, not owner decisions. IC-6 (lease
  length / worker count), IC-9 (barrier wait bound), and IC-10 (`attempts`
  alert threshold) are the only levers that bound the overlap queue, and they
  bound it **operationally only**.
- The registry mechanism and the corrected bound are clarifications within the
  existing contract; if the owner considers either a change to an existing
  decision's semantics, it should be re-approved as a new amendment. Recorded
  here as within the existing decisions.
- Multi-instance safety remains a **P4 limitation** (R13); no owner decision on
  it is made or pre-committed here.

**Round 60 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. No implementation was
performed. P3-M3.2 implementation remains unauthorized pending the owner's
review and approval of the corrected contract and implementation plan.**

## 57. Round 61 (2026-12-19) — P3-M3.2 barrier wake-up race and registry retirement race closed (documentation only)

> Numbering convention (carried from §55/§56): §49 = Round 50, §50 = Round 52,
> §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58, §55 =
> Round 59, §56 = Round 60, **§57 = Round 61**.

### 57.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `fc969973f68f5a2ec36546a17c0b35b4eb79a4f8` (Round 60 commit), working tree
  clean. Branch `main`, remote `git@github.com:repoid/online-chess.git`.
- Documentation only. Two **races inside the Round 60 contract detail** are
  closed before implementation starts. No Rust, migrations, schema, dependency,
  `.proto`, or CI change.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. **R13 single-instance / process-local is
  unchanged** — both corrections stay inside the process-local registry. The
  **M3.2 ↔ P3-M4 boundary is unchanged**. The aggregation rule (R59-3), the
  registry key and outcome lattice, the registration rule, and the lock order
  are unchanged in substance; only the "re-insert" allowance is withdrawn and
  the wake-up protocol is made race-free.
- Recorded as an **in-revision reconciliation** ("Round 61 corrections,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50/56/57/58/59/60 precedent. **No revision
  bumps.**
- Rationale for not requiring a new owner decision: *how* the barrier waits
  without losing a wake-up, and what happens to a registry entry whose row or
  connection is retired mid-flight, were never owner decisions — they were
  Round 60 *contract details* recorded in plan §3.1/§3.3/§7.2/§8.3a/§9.2/§14
  and ADR-0005 §13.

### 57.2 Defect 1 — the barrier wake-up could be lost (R61-1)

- **Gap.** Round 60's rule 2/4 stated that `record` **and** cleanup **notify**,
  and implied that this is sufficient for a waiting barrier not to miss a
  terminal transition. It is **necessary but not sufficient**. Exact
  `tokio::sync::Notify` semantics:
  - `notify_waiters()` wakes **only waiters already registered** at the call
    instant; when none are registered it performs **no wake-up and stores no
    permit**.
  - `notify_one()` wakes at most one waiter; if no waiter is registered it
    stores **exactly one** permit (surplus calls while a permit is stored are
    no-ops).
  - A `Notified` future is **not registered** until it is polled or
    `Notified::enable()` is called; `disable()` unregisters it, and an enabled
    unawaited `Notified` is unregistered on drop.
    *(Superseded by §58: `changed.notified()` registers for `notify_waiters()`
    **at creation**; `enable()` registers for `notify_one()` only; and there is
    no `disable()` — drop unregisters. See §58.2.)*
- **Interleaving.** A barrier reads the aggregate (`Pending`), then a `record`
  (or a cleanup) runs and notifies **before** the barrier's `Notified` is
  created/registered. The notification is discarded, and the barrier awaits a
  future that can never be woken by that transition — it blocks until **IC-9**
  expires even though every outcome is known. The window is between the read
  and the wait, so it is open on every barrier iteration, not just the first.
- **Consequence if left unfixed.** A spurious IC-9 timeout on a row whose
  outcomes are all terminal; under retry the row is reclaimed and re-dispatched,
  so the defect presents as an intermittent "the outbox stalls after delivery"
  symptom that is hard to attribute.

### 57.3 Defect 2 — a retired key could be re-created (R61-2)

- **Gap.** Round 60's rule 6(e) allowed a record racing a cleanup to "re-insert a
  terminal entry that is never read and is removed when its row is marked",
  described as bounded. That is **false for a marked row**: a row is marked
  **exactly once** (`dispatched_at` is set, and the §6.2 mark predicate requires
  `dispatched_at IS NULL`), so cleanup (a) never runs a second time for that
  row. A record arriving after cleanup (a) — or after cleanup (b), which removes
  the disconnecting connection's entries — re-inserts an entry that **nothing
  will ever remove**. The entry is a **permanent orphan**.
- **Secondary consequence.** The "bounded by live pairs" claim in Round 60 was
  an assertion. With the re-insert allowance it was not actually guaranteed: a
  long-lived process could accumulate orphan entries for dead connections.
- **Consequence if left unfixed.** Unbounded registry growth across a process
  lifetime, plus a barrier that could read a stale terminal outcome for a key it
  should have read as absent.

### 57.4 Approaches evaluated

- **R61-1 — selected: `Notified::enable()` before the read, re-read after every
  wake-up.** Registering the waiter before reading closes the window; treating
  the notify as a hint and the aggregate as authoritative state makes any
  spurious or duplicated wake harmless. No new state.
- **R61-1 — rejected: `notify_waiters()` alone (the Round 60 rule).** Same
  window; the fix is ordering, not a different primitive.
- **R61-1 — rejected: `notify_one()` alone.** One stored permit cannot serve N
  barrier waiters: under the reclaim overlap workers A and B can both be in the
  barrier for the same row, and only one would wake. The R58-3 argument that a
  single permit suffices **does not transfer**, because that `Notify` has exactly
  one consumer per channel while `changed` has N barrier waiters.
- **R61-1 — rejected: a `watch`-based generation counter.** Equivalent in
  strength, but it adds a second reactive field, a per-read comparison, and a
  new invariant ("the counter never decreases") to maintain and test. **Not
  adopted** — the existing `Notify` plus ordering achieves the same result.
- **R61-1 — rejected: tombstones for retired keys.** Would make an absent entry
  distinguishable from a retired one, but rule 4 only needs "absent ⇒ terminal",
  so the distinction is unused (see R61-2).
- **R61-2 — selected: merge-if-present, drop-if-absent; registration is the sole
  creator of entries.** A record over an absent key means the pair was already
  retired by cleanup (a) or cleanup (b), both of which already notified, so the
  drop loses **no wake-up and no information**. No new state, no new lock.
- **R61-2 — rejected: tombstones.** Would keep a record for a retired key,
  which rule 4 never reads.
- **R61-2 — rejected: fencing `record` by the claim token.** Round 60 already
  ruled out record-path fencing (attempt-agnostic key, rule 5); re-opening it
  would add a durable lookup on the hot path for no gain, because the fence that
  matters is the token validated at the mark.

### 57.5 R61-1 — the barrier wake-up protocol (selected)

```rust
let waiter = changed.notified();
waiter.as_mut().enable();           // (1) register BEFORE the read
loop {
    let outcomes: Vec<PairOutcome> = /* short mutex read per c in E, no lock held */;
    if all_terminal(&outcomes) {    // (2) apply the R59-3 rule
        waiter.as_mut().disable();  // (3) unregister; this barrier has decided
        break;
    }
    waiter.await;                   // (4) wakes on the next record/cleanup notify
}
```

*(Superseded by §58: `Notified` is `!Unpin`, so `waiter.as_mut().enable()` needs
a pinned future; `waiter.await` consumes it; a completed future is fused; and
`disable()` does not exist in Tokio 1.54.2 — see §58.5 for the corrected
create-before-read form.)*

*(Superseded by §59: `all_terminal(&outcomes)` is the Round 56 two-clause
predicate "every terminal **and** none `Failed`", which R63-2 collapses to the
single condition `N = ∅` — "every `c ∈ E` terminal" already excludes `Failed`
because `Failed` is non-terminal. Equivalently the loop's break condition is
`outcomes.iter().all(|o| matches!(o, Written | Disconnected))` per plan §3.3.)*

Normative rules, recorded in plan §3.1/§3.3/§7.2/§9.2 and ADR-0005 §13:
1. `enable()` the waiter **before** the aggregate read.
2. **Re-read after every wake-up** — the notify is an **edge hint**, the
   aggregate is the **authoritative state**; a spurious wake is harmless.
3. `notify_waiters()` is **required**; `notify_one()` is **rejected**.
4. **No lock is held across the enable, the read, or the `await`** (extends
   Round 60 rule 7, which already forbade holding a lock across any await or
   notify).
5. **Cancellation is safe:** dropping the enabled `Notified` unregisters the
   waiter, and a notify issued with no registered waiter is **not lost
   information** — the barrier re-reads on entry and after every wake.
6. **Every mutating path notifies** — `record` with the key present, cleanup (a)
   on mark, cleanup (b) on disconnect, and the R58-2 cancellation
   classification — **except a dropped record** (R61-2).

The exact `Notify` semantics relied on above are recorded as requiring
verification against the Tokio version in `Cargo.lock` (**IC-5**).

### 57.6 R61-2 — entry retirement (selected)

- `record(key, outcome)` is **merge-if-present, drop-if-absent**: absent ⇒ the
  call is a no-op (no entry created, no notify issued).
- **Registration is the sole creator of entries**, and it happens only in the
  claim step's `L_game` critical section, before any `push` (Round 60 rule 1,
  unchanged).
- **Consequences:** no tombstones, no new field, no new lock, and **no
  lock-order change** — `record` stays a registry-mutex **leaf**, and retirement
  keeps `L_game` → registry mutex (acyclic).
- **Boundedness proved:** each key is **created at most once and removed at
  most once** per process lifetime, because (i) a marked row is never
  re-registered (the head-only claim advances past it), (ii) a different row is a
  different `version`/`kind` key, and (iii) a reconnect is a **new physical
  identity** per AM-4, hence a new `ConnectionId`. The registry is therefore
  bounded by the number of **live** `(row, connection)` pairs. This upgrades the
  Round 60 claim from an assertion to a consequence of the lifecycle.
- Rule 4's "absent entry is terminal" and the invariant "*absent + registered +
  undispatched* never arises" **remain sound**: absence now has exactly two
  causes (row marked, connection unregistered), both terminal.

### 57.7 Tests and concrete sequences updated (plan §8.3a, §8.3, §14)

- **R61-3 — twelve required interleaving tests**, added to the plan's §14 test
  matrix as a normative table, each stating the expected **registry state**,
  **barrier result**, **mark result**, and **cleanup result**:
  1. notify between the aggregate read and the would-be wait (R61-1);
  2. notify before waiter registration (R61-1);
  3. multiple barrier waiters observing one terminal transition — distinguishes
     `notify_waiters` from `notify_one`;
  4. `Written` then stale `Failed` before the mark (R60-1 merge preserved);
  5. `Written` → mark → cleanup → delayed stale `Failed` — record **dropped**,
     **no orphan** (R61-2);
  6. disconnect → cleanup → delayed writer/lifecycle report — record **dropped**,
     no orphan (R61-2);
  7. record racing **row** retirement, both lock-acquisition orders (R61-2);
  8. record racing **connection** retirement, both orders (R61-2);
  9. repeated late reports, N = 3/8/20 — entries never recreated, registry size
     == live pairs (R61-2 boundedness);
  10. a valid peer's `Written` visible until the mark decision (R59-3 preserved);
  11. no snapshot overtakes an unresolved terminal event for duplicate counts
      2/3/8, and no IC-9 timeout when all outcomes are known (R61-1 + R60-2);
  12. no handle or notification silently lost — exactly one resolution per taken
      handle, every retirement notifies, every wake re-reads, and no `Notified`
      waiter is left registered after a barrier has decided.
- **Two new concrete sequences** added to plan §8.3a (before §9): the
  notify-before-registration interleaving and the delayed-record-after-cleanup
  interleaving.
- The Round 60 test list in §14 is **preserved**, not replaced; the R61-3 table
  is added next to it.

### 57.8 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 61
  corrections paragraph); **§2.9** (new, Round 61 recording conventions); §3.1
  step 6 (barrier rewritten as enable-before-read); §3.3 (rule 2 merge-if-present
  / drop-if-absent; rule 4 corrected barrier read; rule 6(e) permanent-orphan
  correction; rule 7 lock-order addition; **new "Notification protocol (R61-1,
  normative)"**, **new "Entry retirement (R61-2, normative)"**, **new "Rejected
  alternatives"** blocks); §3.4 item 8; §6.2 cleanup-on-mark bullet; §7.2
  mechanism bullet; §8.3a **sequences 11 and 12**; §9.2; §14 (corrected cleanup
  notifications bullet; **new "R61-3 required interleaving tests (normative)"**
  table); §16 (**no new IC**; authorization status).
- `docs/architecture/decisions/0005-persistence.md` — status block + Date
  (Round 61 note, within rev. 5); §13 rule 2 (merge-if-present / drop-if-absent);
  §13 rule 4 (corrected barrier read); §13 rule 6(e) (permanent orphan,
  sole-creator proof); **§13 "Round 61 corrections" block** with the R61-1 Rust
  snippet and six normative rules, the R61-2 retirement rule, the rejected
  alternatives, and "no new IC"; revision history (**Round 61 corrections
  entry**).
- `docs/architecture/multiplayer.md` — header + Date (Round 61 note, within
  rev. 11); §6.4 (Reporting, Merge, Barrier read, Attempt association, Cleanup,
  Lock order bullets rewritten); §7.3d (delivery protocol: enable-before-read
  and drop-if-absent); §7.4 (invariant row); revision history (**Round 61 entry**).
- `docs/architecture/implementation-roadmap.md` — P3-M3 status block (Round 61
  paragraph); **Gate (Round 61)**; M3.2 scope (Round 61 scope additions) and
  M3.2 **Gate (Round 61)**; revision-history row.
- `docs/architecture/review-notes.md` — this §57 entry.

### 57.9 Verification performed

- Consistency greps over the touched files for `PairCompletionRegistry`,
  `notify_waiters`, `notify_one`, `enable`, `tombstone`, `merge-if-present`,
  `drop-if-absent`, `R60-1`, `R61-1`, `R61-2`, `re-insert`, and `no lock held`.
  Remaining "re-insert" hits are the historical Round 60 text quoted and then
  marked **corrected**.
- Confirmation that **no owner decision text changed**: OD-1, AM-1…AM-4, and
  D-1…D-12 verified unchanged; R13 process-local limitation preserved; the
  **M3.2 ↔ P3-M4 boundary unchanged**.
- Confirmation that the three-operation channel interface is preserved — no
  fourth public operation, no new `OutboxMessage` field, no schema change, and
  no new dependency.
- Confirmation that the lock order `L_game` → registry mutex → channel mutex is
  acyclic, that `record` remains a registry-mutex **leaf**, and that **no lock
  is held across the enable, the read, or the `await`**.
- Confirmation that the Round 60 mechanism is **amended, not replaced**: the
  aggregation rule (R59-3), the registry key and lattice, the registration rule,
  and the cleanup cases (a)–(d) are unchanged; only rule 6(e)'s allowance is
  withdrawn and the wake-up protocol is made race-free.

### 57.10 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Rounds 56–60). **IC-1 gates the
  P3-M4 design.** **No new IC is introduced** by R61-1 or R61-2: both are
  normative contract details, not implementation choices. IC-9 still bounds the
  barrier wait, and its existing condition ("the barrier must not hold `L_game`
  across the wait") is preserved.
- The exact `tokio::sync::Notify` semantics relied on by R61-1 must be verified
  against the Tokio version in `Cargo.lock` at implementation time (**IC-5**).
  If a different Tokio version has different registration semantics, the
  enable-before-read ordering must be re-checked; it is expected to hold for all
  `Notify` versions since `enable()` has existed since `Notify`'s introduction.
  *(Superseded by §58: this verification is **discharged** — the semantics were
  checked against the pinned **Tokio 1.54.2** source, and the create-before-read
  ordering holds on that version.)*
- The two corrections are clarifications within the existing contract; if the
  owner considers either a change to an existing decision's semantics, it should
  be re-approved as a new amendment. Recorded here as within the existing
  decisions.
- Multi-instance safety remains a **P4 limitation** (R13); no owner decision on
  it is made or pre-committed here.

**Round 61 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. No implementation was
performed. P3-M3.2 implementation remains unauthorized pending the owner's
review and approval of the corrected contract and implementation plan.**

---

## 58. Round 62 (2026-12-19) — P3-M3.2 Tokio `Notified` future lifecycle corrected (documentation only)

> Numbering convention (carried from §55/§56/§57): §49 = Round 50, §50 =
> Round 52, §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58,
> §55 = Round 59, §56 = Round 60, §57 = Round 61, **§58 = Round 62**.

### 58.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `b9027c57bdb54401e527f487c019456b20921857` (Round 61 commit), working tree
  clean. Branch `main`.
- Documentation only. One **contract-detail correction inside the Round 61
  barrier wake-up protocol**: the normative Rust example and the described
  `tokio::sync::Notify` lifecycle were invalid. No Rust, migrations, schema,
  dependency, `.proto`, or CI change.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. **R13 single-instance / process-local is
  unchanged.** The **M3.2 ↔ P3-M4 boundary is unchanged**. The aggregation rule
  (R59-3), the registry key and outcome lattice (R60-1), the unbounded
  overlap bound (R60-2), R61-1's race **conclusion**, R61-2
  merge-if-present / drop-if-absent retirement, the registration rule, the
  cleanup rules, and the lock order are **unchanged in substance**; only the
  notification-future lifecycle wording is corrected.
- Recorded as an **in-revision reconciliation** ("Round 62 corrections,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50/56/57/58/59/60/61 precedent. **No revision
  bumps.**
- Rationale for not requiring a new owner decision: *how* a `Notified` future
  is created, pinned, enabled, awaited, and released was never an owner
  decision — it was a Round 61 *contract detail* recorded in plan §3.3/§7.2/§9.2
  and ADR-0005 §13. The owner decision surface (OD-1, AM-1…AM-4, D-1…D-12) is
  untouched.

### 58.2 Defect — the Round 61 notification example was not valid (R62-1)

- **Gap.** The Round 61 protocol had the right **ordering objective** (create the
  waiter before the read, re-read after every wake-up) but its normative Rust
  example and its description of `tokio::sync::Notify` were wrong:
  - `waiter` was **not pinned**, yet `waiter.as_mut().enable()` requires
    `Pin<&mut Notified>` — `Notified` is **`!Unpin`**.
  - `waiter.await` **consumes** the future, and the same future was then used
    again on the next iteration **without reset or recreation**.
  - A completed `Notified` future is **fused**: later polls return `Ready`
    immediately, so a reused future would spin instead of waiting.
  - The document claimed a `Notified` future is "**not registered** until polled
    or `Notified::enable()` is called" and that `disable()` unregisters it. Both
    are wrong for `notify_waiters()`.
- **Verified semantics (Tokio 1.54.2, pinned in `Cargo.lock`; IC-5 discharged):**
  - `changed.notified()` **creates** the `Notified` future. Tokio guarantees it
    receives every `notify_waiters()` call made **after creation**, even before
    the future is polled or enabled.
  - `Notified::enable(self: Pin<&mut Self>) -> bool` registers the future for
    **`notify_one()` only**, is optional, and has **no effect** on
    `notify_waiters()` wake-ups.
  - `Notified` is **`!Unpin`**; it must be pinned before `enable()` or polling.
  - A completed `Notified` future is **fused**.
  - **`Notified::disable()` does not exist** — unregistration happens on
    **drop**.
- **Consequence if left unfixed.** The example would not compile (`enable()` on
  an unpinned `!Unpin` future), and the loop would either not compile or spin on
  a fused future. The guarantee that a terminal transition is never missed would
  be asserted on an invalid mechanism.

### 58.3 Approaches evaluated

- **(A) Pin the future once and reset it with `Pin::set` between iterations** —
  valid: `pinned.set(changed.notified())` re-creates the inner future. Kept as
  an allowed alternative, but the per-iteration fresh future is simpler and has
  no reset-ordering trap.
- **(B) Create a fresh pinned future on every iteration (selected)** — matches
  the candidate shape in the Round 62 brief, compiles against Tokio 1.54.2, and
  closes the race: creation happens before the read, so any notify after
  creation is received.
- **(C) Replace `Notify` with a `watch` generation counter** — equivalent but
  adds a reactive field, a per-read comparison, and a new invariant. **Not
  adopted** (already rejected in Round 61).
- **(D) Keep `enable()` as mandatory** — rejected as a *requirement*: it is not
  needed for `notify_waiters()`. Retained as an **optional** call when the
  notification strategy also uses `notify_one()`.

### 58.4 R62-1 — the corrected Tokio 1.54.2 contract

- `changed.notified()` **creates** the future; registration for
  `notify_waiters()` happens **at creation**.
- `Notified::enable()` requires `Pin<&mut Notified>`, registers for
  `notify_one()` only, and is **optional** for `notify_waiters()`.
- A completed future is **fused** — never reused as a new wait.
- There is **no `disable()`**; dropping the future unregisters the waiter.
- **The no-lost-wakeup guarantee is not weakened**: Round 61's ordering
  objective is preserved, only the mechanism description is corrected.

### 58.5 R62-2 — the protocol renamed "enable-before-read" → "create-before-read"

```rust
loop {
    let notified = changed.notified();   // (1) CREATE before the read
    tokio::pin!(notified);               // (2) pin: Notified is !Unpin
    notified.as_mut().enable();          // (3) optional; notify_one() only

    let outcomes = read_pair_aggregates();   // (4) authoritative read, no lock held

    if all_terminal(&outcomes) {
        break;                               // (5) drop unregisters this waiter
    }

    notified.as_mut().await;                 // (6) fresh future each iteration
}
```

*(Superseded in part by §59: `all_terminal(&outcomes)` is the Round 56
two-clause predicate, collapsed by R63-2 to the single condition `N = ∅`
("every `c ∈ E` terminal" already excludes `Failed`). The loop body is unchanged
— R63-1 corrects only the **predicate** at (5) and the **wait condition** it
guards, not the create-before-read ordering.)*

Normative rules, recorded in plan §3.1/§3.3/§7.2/§9.2 and ADR-0005 §13:

1. **Create** the `Notified` (and `tokio::pin!` it) **before** the aggregate read
   on **every** iteration.
2. `enable()` is retained only when the notification strategy also uses
   `notify_one()`; it is **not required** for `notify_waiters()`.
3. **Re-read the authoritative aggregate after every wake-up** — the notify is an
   **edge hint**, the aggregate is the **authoritative state**; a spurious wake
   is harmless.
4. Use a **fresh future per iteration** (or explicitly reset the pinned future);
   never poll a completed future as if it were a new wait.
5. `notify_waiters()` is **required**; `notify_one()` is **rejected** — one
   stored permit cannot serve N barrier waiters.
6. **No registry mutex or other lock is held across the create, the read, or the
   await.**
7. **Cancellation is safe:** dropping the `Notified` unregisters the waiter
   (there is no `disable()`); a notify issued with no created waiter is **not
   lost information**, because the barrier re-reads on entry and after every
   wake.

Why the race is closed:

- A notification **before the aggregate read** is harmless — the read already
  observes the terminal state, so the iteration breaks without awaiting.
- A notification **between the read and the await** is **received**, because the
  future was created before the read and Tokio guarantees post-creation
  `notify_waiters()` delivery.
- The **next iteration cannot reuse a completed future**, because it is fused;
  a fresh future is created before the next read.

### 58.6 R62-3 — test-wording corrections and new implementation-level tests

- The Round 61 R61-3 item (2) is rewritten from "notify before waiter
  registration" to "**notification after future creation but before the
  aggregate read**"; the plan §14 rows that said "registers via `enable()`" and
  "`disable()`" are rewritten (a `Notified` created **before** the read drops its
  future; one created **after** the notify captures the post-notify counter, so
  the barrier reads `Written` and proceeds).
- **Ten planned-not-executed implementation-level tests** added to plan §14
  (normative; **not** claimed as executed):
  1. Notification after future creation but before the aggregate read.
  2. Notification after the aggregate read but before the await.
  3. Multiple waiters awakened by one `notify_waiters()` call.
  4. A wake-up followed by a second wait using a fresh future.
  5. A spurious or unrelated wake-up while the aggregate remains `Pending`.
  6. A terminal aggregate discovered on the next read without awaiting.
  7. Cancellation while the waiter is enabled or awaiting.
  8. No repeated polling of a completed `Notified` future.
  9. No lock held across the await.
  10. No IC-9 timeout when the aggregate becomes terminal and the notification
      is delivered.

### 58.7 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (Round 62
  corrections paragraph); **§2.10** (new, Round 62 recording conventions); §3.1
  step 6 (create-before-read); §3.3 rule 4 and rule 7; **§3.3 "Notification
  protocol" rewritten** with the verified Tokio 1.54.2 semantics, the
  create-before-read example, and seven normative rules; summary barrier bullet;
  §8.3a case 11; §9.2; §14 (R61-3 rows 1–2 corrected; **new "R62-3
  implementation-level barrier tests"** table); §16 (R61-1 bullet corrected, IC-5
  discharged, no new IC); rejected-alternatives bullet.
- `docs/architecture/decisions/0005-persistence.md` — status block + Date (Round
  62 note, within rev. 5); §13 dispatcher step 6; §13 registry rule 4; §13
  **Round 61 corrections block** with the corrected R61-1 Rust snippet and rules;
  revision-history **Round 61 R61-1 sub-bullet rewritten** and **new Round 62
  corrections entry**.
- `docs/architecture/multiplayer.md` — header + Date (Round 62 note, within
  rev. 11); §6.4 (Barrier read bullet rewritten); §7.3d (create-before-read);
  §7.4 (invariant row); revision history (**Round 61 R61-1 bullet corrected,
  R61-3 item (2) corrected, new Round 62 entry**).
- `docs/architecture/implementation-roadmap.md` — P3-M3 status block (Round 62
  paragraph); **Gate (Round 62)**; M3.2 scope additions (create-before-read wait
  loop, ten R62-3 tests); the Round 61 gate text corrected; revision-history row.

### 58.8 Verification performed

- Tokio **1.54.2** confirmed pinned in `Cargo.lock`; the `Notified` contract was
  verified against the crate **source** (`src/sync/notify.rs`): `!Unpin`,
  `notified()`, `notify_one()`, `notify_waiters()`, `impl Notified`, `enable()`,
  the `Future` impl, and the `Drop` impl. **No `disable()` method exists.**
- The candidate loop shape was compiled against `tokio = "=1.54.2"` in a
  scratch crate and confirmed compile-valid, including `tokio::pin!` + `as_mut()`
  and the `Pin::set` reset alternative. Both shapes were also **executed**: a
  `notify_waiters()` issued after the barrier reached its `await` wakes it, the
  re-read observes the terminal aggregate, and the barrier returns **without**
  hitting the wait bound. This is the mechanism check behind discharging the
  barrier IC-5 step; it is **not** a claim that any P3-M3.2 test suite ran.
- Consistency greps over the five touched files for `enable-before-read`,
  `disable()`, `not registered`, `registers via enable()`, and
  "register before". Remaining hits are historical Round 61 text quoted and then
  explicitly marked **withdrawn/corrected**, plus unrelated "not registered"
  uses referring to connection registration rather than `Notified` registration.
- Confirmation that **no owner decision text changed**: OD-1, AM-1…AM-4, and
  D-1…D-12 verified unchanged; R13 process-local limitation preserved; the
  **M3.2 ↔ P3-M4 boundary unchanged**.
- Confirmation that no schema, database, dependency, protobuf, or runtime change
  was made; the three-operation channel interface, the lock order, and the
  barrier interface are unchanged.

### 58.9 Remaining open items

- **IC-1…IC-14** remain open (unchanged from Rounds 56–61). **No new IC is
  introduced** by R62-1/R62-2/R62-3. The Round 61 IC-5 verification step for the
  barrier protocol is **discharged** by this round (Tokio 1.54.2 verified);
  IC-9 still bounds the barrier wait and its existing condition ("the barrier
  must not hold `L_game` across the wait") is preserved.
- The ten R62-3 implementation-level tests are **planned, not executed** — they
  become acceptance criteria only when P3-M3.2 implementation is authorized.
- Multi-instance safety remains a **P4 limitation** (R13); no owner decision on
  it is made or pre-committed here.

**Round 62 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. No implementation was
performed. P3-M3.2 implementation remains unauthorized pending the owner's
review and approval of the corrected contract and implementation plan.**

---

## 59. Round 63 (2026-12-19) — P3-M3.2 completion-barrier wait predicate reconciled with `Failed` non-terminality (documentation only)

> Numbering convention (carried from §55/§56/§57/§58): §49 = Round 50, §50 =
> Round 52, §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58,
> §55 = Round 59, §56 = Round 60, §57 = Round 61, §58 = Round 62,
> **§59 = Round 63**.

### 59.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `30735919274a2988c0394b002dd978583061b9f0` (Round 62 commit), working tree
  clean. Branch `main`.
- Documentation only. One **contract-detail correction to the completion
  barrier's wait condition**, plus the reconciliation of every contradictory
  statement of that condition across the five architecture documents. No Rust,
  migrations, schema, dependency, `.proto`, or CI change.
- **No owner decision changed.** OD-1 (Option A, transactional outbox) and
  AM-1…AM-4 are preserved verbatim. **R13 single-instance / process-local is
  unchanged.** The **M3.2 ↔ P3-M4 boundary is unchanged**. The outcome lattice
  `Pending < Failed < Disconnected < Written` and its monotone merge (R59-3,
  R60-1 rules 1–3), the registry key and ownership (R60-1), unbounded overlap and
  bound-independent correctness (R60-2), R61-1's race **conclusion**, R61-2
  merge-if-present / drop-if-absent retirement, the R62 **create-before-read**
  protocol, and the lock order `L_game` → registry mutex → channel mutex are
  **unchanged in substance**; only the predicate that decides **when the barrier
  stops waiting** is corrected.
- Recorded as an **in-revision reconciliation** ("Round 63 corrections,
  2026-12-19") within ADR-0005 rev. 5, multiplayer.md rev. 11, and roadmap
  rev. 11 — following the Round 50/56/57/58/59/60/61/62 precedent. **No
  revision bumps.**
- Rationale for not requiring a new owner decision: *when* the barrier stops
  waiting was never an owner decision — it was a Round 56/60 **contract detail**
  recorded in plan §3.1/§3.3/§6.2/§7.2 and ADR-0005 §13. The owner decision
  surface (OD-1, AM-1…AM-4, D-1…D-12) is untouched.

### 59.2 Defect — the barrier wait condition contradicted `Failed` non-terminality (R63-1)

- **Gap.** Round 56 (R56-1) established that `Failed` is **non-terminal,
  retryable, and blocks the mark**. Round 60 (R60-1 rule 4) and Round 61
  (R61-1) then described the barrier as waiting on `changed` "**while any
  aggregate is `Pending`**", and the normative examples said to `await` "**only
  while the aggregate is still `Pending`**".
- **Contradiction.** Under that wording a barrier that observes `Failed` finds
  no `Pending` aggregate, exits the loop, and — holding no satisfied state — must
  either mark (wrong: `Failed` blocks the mark) or leave without marking. The
  second reading silently **abandons the row** while an **overlapping retry** is
  still in flight on the same physical connection, and that retry is precisely
  the path by which `Written` is merged into the **same** registry entry via the
  lattice max (R60-1 rule 3).
- **Consequence if left unfixed.** The outbox stalls for one dispatch cycle:
  the row is left undispatched even though the correct outcome (`Written`) was
  available microseconds later, so recovery is driven by lease expiry rather than
  by the merge. The failure presents as an intermittent "the notification
  arrives late even though the write succeeded" symptom that is hard to
  attribute, and it is **not** an IC-9 timeout — the barrier simply stops early.
- **Second defect (R63-2).** The mark condition was stated in **two clauses** —
  "every eligible recipient is terminal (`Written`/`Disconnected`)" **and** "none
  is `Failed`". Under the lattice these are the **same** condition, because
  `Failed` is non-terminal: `N = ∅` already excludes `Failed`. Two clauses imply
  two checks that could disagree, and the Round 56 text did not state that they
  cannot.
- **Third defect (R63-3).** The relationship between **registration** over an
  existing entry and the **record** path was not stated explicitly, leaving open
  whether a retry could reset a `Failed` aggregate to `Pending` (erasing the
  prior outcome) or whether a stale re-registration could mask a peer's
  `Written`.

### 59.3 Approaches evaluated

- **Selected (R63-1): wait while any aggregate is non-terminal.** The predicate
  becomes `N = {c ∈ E : A(c) ∈ {Pending, Failed}}`, and the barrier waits while
  `N ≠ ∅`. This makes the wait condition a direct function of the **same**
  aggregate the Round 56 rule already reads, so no new state, field, lock, or
  channel operation is introduced, and the lattice stays the single source of
  truth.
- **Rejected: treat `Failed` as terminal-but-negative.** Would let the barrier
  exit on `Failed`, but then the row is dispatched with a `Failed` recipient —
  contradicting R56-1's "no partial-success mark" — or requires a separate
  negative-terminal branch that duplicates the lattice.
- **Rejected: reset `Failed → Pending` on re-registration.** Would restore the
  "wait while `Pending`" wording, but it **erases** the prior `Failed` outcome,
  breaks monotonicity (the merge would no longer be order-independent), and would
  let a stale re-registration overwrite a peer's `Written`.
- **Rejected: abort immediately upon observing `Failed`.** The defect being
  corrected: it discards the in-flight overlapping retry, which is the only path
  that can lift the aggregate to a terminal outcome without a full lease expiry.

### 59.4 Selected contract — the four-state barrier machine (normative)

Recorded in plan §7.2 as the normative state machine, and mirrored in §3.1,
§3.3, §6.2, §10, and ADR-0005 §13 / multiplayer.md §6.4/§7.3/§7.4:

- **Formalism.** Let `A(c)` be the pair aggregate for connection `c`. An
  **absent** entry means `Disconnected` (R58-2). Define
  `NonTerminal(c) := A(c) ∈ {Pending, Failed}` and
  `Terminal(c) := A(c) ∈ {Written, Disconnected}`; then
  `N = {c ∈ E : NonTerminal(c)}` and `T = {c ∈ E : Terminal(c)}`, and `E = N ⊎ T`.
  The state is decided **only** from the aggregate — the `changed` notify is an
  **edge hint**, never the state.
- **State 1 — satisfied.** `E` empty (vacuously satisfied, §7.3) or `N = ∅` ⇒
  attempt the fenced mark (token + `dispatched_at IS NULL`), then cleanup (a).
- **State 2 — waiting on `Pending`.** Some `c ∈ N` has `A(c) = Pending` ⇒ do not
  mark, keep waiting via the create-before-read loop, bounded by **IC-9**.
- **State 3 — waiting on `Failed`** (R63-1, the correction). All of `N` are
  `Failed` ⇒ do not mark, **keep waiting**, bounded by **IC-9**, for an
  **overlapping retry** on the same physical connection to call `record` with
  `Written`/`Disconnected`, which merges into the **same** entry via the lattice
  max, moves that connection from `N` to `T`, and notifies `changed`. The barrier
  wakes, **re-reads**, and re-decides.
- **State 4 — wait bound exceeded (IC-9).** `resolve_all(Completion::Failed)` on
  the queued handles, then **abort the dispatch cycle without marking**. The row
  stays **undispatched and reclaimable**; the next claim recomputes `E` from the
  delivered watermark alone (R57-2). **No `Failed` aggregate is treated as a
  successful terminal completion.**
- **R63-2 — one predicate.** "Every `c ∈ E` terminal" and "no `c ∈ E` is
  `Failed`" are the **same** condition `N = ∅`. The historical two-clause
  phrasing is retained in place and annotated, not rewritten.
- **R63-3 — no `Failed → Pending` reset.** Registration over an existing entry
  is a **no-op** (rule 1): over `Failed` it leaves `Failed`; over a terminal
  outcome it preserves it. This is **distinct** from the `record` path (R61-2:
  merge-if-present, drop-if-absent). A retry never erases a prior outcome, and a
  stale re-registration cannot mask a peer's `Written`.
- **Invariants (unchanged, restated).** `L_game` is never held across the create,
  the read, or the `await`; the registry mutex is a leaf on the record path;
  duplicates are deduped by the client's version rules under **AM-2**; the mark is
  fenced on the token, so exactly one worker marks.

### 59.5 IC accounting — no new IC

- **IC-9 is unchanged in value and in text** and now governs **both** waiting
  states (2 and 3). Its existing condition — "the barrier must not hold `L_game`
  across the wait" — still holds, because no lock is held across the create, the
  read, or the `await`.
- **R63-1** adds no field, no lock, no channel operation, and no schema change.
- **R63-2** is a rephrasing of the same rule. **R63-3** makes an existing rule
  explicit. **No new IC** is introduced; IC-1…IC-14 are otherwise unchanged.

### 59.6 Tests and concrete sequences updated

**Ten planned-not-executed barrier state-machine tests** added to plan §14
(R63-3), each stating the **registry state**, **barrier result**, **mark result**,
and **cleanup behavior**:

1. `Pending` transitions to `Written` while the barrier waits (state 2 → state 1)
   ⇒ satisfied, mark succeeds (1 row, token match), cleanup (a) removes `(H,A)`.
2. `Pending` transitions to `Failed` (state 2 → state 3) ⇒ wakes, re-reads,
   `N ≠ ∅`, **does not mark and keeps waiting** — must not exit the loop.
3. `Failed` remains while a same-row retry is in flight ⇒ `reg(Pending)` over the
   existing key is a **no-op**; the aggregate stays `Failed`; barrier stays in
   state 3; no cleanup by the waiting worker.
4. Existing `Failed` + retry success ⇒ merge to `Written` (lattice max) ⇒
   `N = ∅` ⇒ satisfied; the token-matching worker marks, a stale worker's mark
   returns **0 rows**; cleanup (a) by the marking worker only.
5. Existing `Failed` + retry failure ⇒ `record(Failed)` is a **no-op**; the
   aggregate stays `Failed`; barrier stays in state 3; no mark.
6. `Failed` with **no** successful overlapping attempt ⇒ **IC-9 expiry** ⇒
   `resolve_all(Failed)`, abort **without marking**; row undispatched and
   reclaimable; entry persists per rule 6(c).
7. A stale worker's `Failed` cannot overwrite a peer's `Written` ⇒ merge keeps
   `Written`; `N = ∅` ⇒ satisfied; exactly one mark succeeds.
8. Multiple eligible connections with one `Written` and one `Failed` ⇒ `N = {B}`
   ⇒ **not satisfied**; the `Written` peer alone does not satisfy the barrier.
9. A later `Disconnected` satisfies the terminal condition ⇒ `Disconnected`
   dominates `Failed` ⇒ `N = ∅` ⇒ satisfied; mark succeeds; the device recovers
   by reconnect + fresh snapshot at ≥ `V` (§8.1).
10. A successful terminal event is **not** overtaken by its snapshot (**AM-1**)
    ⇒ the event row is marked; the snapshot row is a **different** row, claimed
    only after the mark.

**New concrete sequence** added to plan §8.3a: **"Barrier waits on a `Failed`
aggregate for an overlapping retry (R63; §7.2 state 3)"** — A's writer fails,
`record(Failed)` + notify; the barrier re-reads `Failed` and stays in state 3; A's
lease expires, B reclaims, `reg(pending)` is a **no-op over `Failed`**, B's write
succeeds, `record(Written)` merges via the lattice max, `N = ∅`, the barrier
wakes and satisfies; A's mark returns 0 rows (stale) and B's returns 1 row with
cleanup (a); the snapshot row is claimed after the mark (AM-1); and the
wait-bound variant (B also fails ⇒ IC-9 ⇒ `resolve_all(failed)` ⇒ abort without
marking).

**Existing sequences corrected:** plan §8.3a sequence 3 (`(H,B) = Failed` ⇒
`N ≠ ∅` ⇒ state 3) and sequence 7 (IC-9 expiry now stated to apply to **both**
waiting states, with the identical abort path in state 3). Plan §10's error/
retry table gains an explicit "Any `Pending` completion" row, and its "Any
`Failed` completion", "All eligible recipients terminal", and IC-9 rows are
rewritten to match.

### 59.7 Files changed

- `docs/architecture/plans/p3-m3.2-postgres-outbox.md` — header (new **Round 63
  corrections** paragraph); **§2.11** (new, Round 63 recording conventions);
  §2.9/Round 61 header blockquote annotated; §3.1 step 4 (registration is a no-op
  over `Failed`) and step 6 (wait condition `N ≠ ∅`); §3.3 barrier rule block
  rewritten, rule 4 updated, and the **notification-protocol Rust snippet**
  rewritten (`all_terminal` → `matches!(o, Written | Disconnected)`); §6.2
  barrier-rule bullet; **§7.2** — the normative **four-state barrier machine** and
  an **Invariants (R63)** block, plus the aggregation bullet; §8.3a sequences 3
  and 7 corrected and **sequence 13 added**; §10 error/retry table; **§14** — the
  **R63-3** ten-case table; **§16** — Round 63 IC accounting; authorization-status
  footer updated to Round 63.
- `docs/architecture/decisions/0005-persistence.md` — Status (new **Round 63**
  paragraph + **Date** line); **new Round 63 corrections bullet** in the revision
  history; §13 step 6 (wait condition), §13 rule 4 (barrier read), the
  **Completion boundary** paragraph (R63-2 collapse), and the R61-1 historical
  wording annotated.
- `docs/architecture/multiplayer.md` — header + **Date** (Round 63 note); §6.4/§7.3
  (two-clause predicate collapsed, wait condition corrected); §7.4-equivalent
  summary paragraph; the Round 61 R61-1 wording annotated; **new Round 63
  corrections entry** in the revision history.
- `docs/architecture/implementation-roadmap.md` — P3-M3 status block (new Round 63
  paragraph); **Gate (Round 63)**; the R56-1 and R60-1 rule-4 summaries corrected;
  **new revision-history row** for Round 63.
- `docs/architecture/review-notes.md` — **this section (§59)**; inline superseded
  markers added to §57.5 (`all_terminal` → `N = ∅`) and §58.5 (`all_terminal`
  → `N = ∅`, loop body unchanged).

### 59.8 Verification performed

- Baseline confirmed: `git status --porcelain` clean at `3073591` before editing;
  only the five architecture documents modified afterwards.
- Contradiction inventory completed across all five documents for
  `still \`Pending\``, `while any aggregate is \`Pending\``,
  `all_terminal`, and the two-clause "every terminal **and** none `Failed`"
  phrasing; every normative site corrected, every historical site annotated.
- Consistency greps after editing: no normative statement now says the barrier
  waits "while any aggregate is `Pending`" or `await`s "only while the aggregate
  is still `Pending`" without an accompanying superseded marker.
- Removed-diff check: no diff line removes or rewords **OD-1**, **AM-1…AM-4**,
  the outcome lattice, R59-3, R60-1, R60-2, R61-1, R61-2, or the R62
  create-before-read ordering.
- Trailing-newline state matches the baseline for every touched file (the plan and
  ADR-0005 intentionally lack a trailing newline, as before).
- No build, test, lint, or migration was run: the change is documentation only.

### 59.9 Remaining open items

- **P3-M3.2 implementation remains NOT AUTHORIZED.** The ten R63-3 tests and the
  new §8.3a sequence are **planned, not executed**, and become acceptance
  criteria only when P3-M3.2 implementation is authorized.
- The **stale `running` indexing run** in the `code-memory` repository remains an
  open blocker for the Code Memory onboarding workstream (unrelated to this
  round; requires one-off SQL or a longer MCP client timeout).
- Multi-instance safety remains a **P4 limitation** (R13); no owner decision on
  it is made or pre-committed here.
- No owner decision on the barrier's **wait bound value** (IC-9) is opened or
  changed here; only which states it governs is stated.

**Round 63 complete. Documentation only, recorded within rev. 11 / rev. 5 with
no revision bump and no owner decision changed. No implementation was
performed. P3-M3.2 implementation remains unauthorized pending the owner's
review and approval of the corrected contract and implementation plan.**

## 60. Round 65 (2026-12-20) — Owner-approved amendment **OD-12**: lifecycle/result invariant reconciled to `Finished | Archived` (documentation only)

> Numbering convention (carried from §55/§56/§57/§58/§59): §49 = Round 50, §50 =
> Round 52, §51 = Round 55, §52 = Round 56, §53 = Round 57, §54 = Round 58,
> §55 = Round 59, §56 = Round 60, §57 = Round 61, §58 = Round 62, §59 = Round 63,
> **§60 = Round 65**.
>
> **Round 64 gap (recorded here for the first time).** Round 64 (2026-12-19,
> commit `2cefb63` "docs: correct R61-3 test 11 barrier predicate to Round 63
> (Round 64)") was a **documentation-only correction to
> `docs/architecture/plans/p3-m3.2-postgres-outbox.md`** (12 insertions,
> 1 deletion) that **never received a review-notes section** — it is recorded
> only inside the plan itself. No section number was reserved for it, so this
> section is **§60 = Round 65**, not Round 64. The gap is documented here and is
> **not back-filled** with a separate section; the numbering convention is
> extended above rather than renumbered.

### 60.1 Scope and baseline

- Baseline verified before editing: `HEAD` == `origin/main` ==
  `d8d617ce87ae880c1581d5777a63f8418bb6e1db` ("P3-M3.2 — M1 Schema Review
  Correction"), working tree clean (`git status --porcelain`, `git diff`,
  `git diff --cached`, and `git ls-files --others --exclude-standard` all empty).
  Branch `main`.
- **Documentation and constraint reconciliation only.** No new milestone is
  authorized; **no `Finished → Archived` transition is implemented**; M2 and
  M4–M9 remain unauthorized and untouched.
- **One new owner decision: OD-12** (§60.2). **OD-1, AM-1…AM-4, D-1…D-12, and
  the §14 decisions #1–#7 are preserved verbatim.**
- Recorded as an **in-revision amendment** ("Round 65 owner-approved amendment
  (OD-12), 2026-12-20") within multiplayer.md rev. 11 and ADR-0005 rev. 5, with
  **no revision bump** — following the Round 50/56/57/58/59/60/61/62/63
  precedent of recording corrections inside an accepted revision.
- The implementation plan `docs/architecture/plans/p3-m3.2-postgres-outbox.md`
  **required no change**: a targeted search found no lifecycle/result invariant
  statement in it (its `lifecycle` matches concern connection lifecycle, not the
  game lifecycle/result relationship). This is recorded here so the absence is
  deliberate, not an oversight.

### 60.2 The amendment — OD-12 (owner-approved 2026-12-20)

- **OD-12.** The lifecycle/result invariant is
  **`lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`**:
  - `Finished` **requires** a result.
  - The non-terminal states `WaitingForPlayers`, `Ready`, and `Active` **require
    `result IS NULL`**.
  - **Archival is a post-finish transition that retains the original result** —
    it never creates, clears, or changes the result, and writes only
    `lifecycle_state` and `archived_at`.
  - The `result` enum is **unchanged** (`white_win`, `black_win`, `draw`,
    `cancelled`).
  - A SQL `CHECK` constraint enforces the relationship, and the application
    transition logic must preserve it.
- **Status: approved by the owner on 2026-12-20** and **applied in place** to
  the documents. It is a **new** decision, not a restatement of an earlier one.
- **Not implemented.** The amendment is recorded as a contract change only; the
  `Finished → Archived` transition itself remains deferred (archival is a
  post-finish operation with no automated trigger in the initial scope).

### 60.3 Identifier gap — OD-2…OD-11 were never issued

- A repository-wide search for owner-decision identifiers found **only `OD-1`**
  in the entire documentation set. **OD-2 through OD-11 were never issued.**
- The identifier **OD-12** is therefore a genuine new decision, and the gap is
  **recorded, not filled retroactively**: no OD-2…OD-11 entries are back-filled
  in the §51.2 OD/AM register or in §14A, so the numbering does not imply twelve
  prior decisions.

### 60.4 Sites reconciled

- **`docs/architecture/multiplayer.md` rev. 11** — §5.1 state table (`Archived`
  row now states that archival retains the result recorded at `Finished`) plus a
  new "Result lifecycle invariant (OD-12 — owner-approved 2026-12-20, §14C)"
  paragraph; §5.3 invariant restatement; §7.3 DDL `CHECK` replaced with
  `CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS NOT NULL))`
  with an explanatory comment; §7.4 invariant table extended to three rows; §7.7
  corruption check reworded; §7.8 archival-retains-result statement; §8.3
  transaction-safety table row; **new §14C** recording the amendment; §15
  revision-history entry; header status and Date lines.
- **`docs/architecture/decisions/0005-persistence.md` rev. 5** — §7 file-adapter
  corruption invariants; §8 enforcement model; §8 retention note; header status
  and Date lines; revision-history entry.
- **`docs/architecture/overview.md` rev. 4** — §4 domain-model rows
  (`LifecycleState`, `GameResult`); §8 persistence invariant; §8 retention /
  owner-decision note; header status line.
- **`docs/architecture/implementation-roadmap.md` rev. 11** — header status
  block; new **Gate (Round 65)** in the P3-M3.2 gate chain; revision-history row.
- **Comment-only code reconciliations** (no behavior change):
  `crates/chess-models/src/record.rs` (`GameRecord::result` doc comment) and
  `crates/chess-models/tests/serde.rs` (test comment) now state the OD-12
  invariant instead of `Finished ⇔ result IS NOT NULL`.

### 60.5 Consistency with the delivered code

- The delivered migration **already matches OD-12**. Commit `d8d617c` changed
  `crates/game-server/migrations/0001_init.sql` line 18 from
  `CHECK ((lifecycle_state = 'finished') = (result IS NOT NULL))` to
  `CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS NOT NULL))`
  (1 insertion, 1 deletion) and appended four real-PostgreSQL tests to
  `crates/game-server/tests/schema.rs` (90 insertions):
  `games_finished_with_result_accepted`, `games_archived_with_result_accepted`,
  `games_archived_without_result_rejected`, and
  `games_non_terminal_with_result_rejected`. The 83-line migration was audited
  in full: no unrelated changes, no rewrite, and **no second migration added**.
- Commit `1b90092` (the preservation/audit work) touched three files —
  `crates/game-server/src/repository/fake.rs`,
  `crates/game-server/src/repository/transition.rs`, and
  `crates/game-server/tests/pg_probe.rs` — 228 insertions, 56 deletions.
- `crates/game-server/src/repository/transition.rs` **already treats `Finished`
  and `Archived` as terminal** (its terminal-state rejection arms reference both
  states) and implements **no `Finished → Archived` transition**; it was **not
  modified** in this round. The same is true of `crates/game-server/src/registry/
  mod.rs`, `crates/game-server/src/repository/mod.rs`,
  `crates/chess-models/src/game.rs`, and `crates/game-server/src/conv.rs`.
- **Baseline discrepancy (reported, not resolved by amending).** The task
  description expected `1b90092` to be the pushed preservation/audit commit and
  the migration/tests to be part of the pending work. In fact `HEAD` and
  `origin/main` were both already at **`d8d617c`**, which contains the migration
  correction and the four tests, with `1b90092` as its parent. A single commit
  containing "migration + tests + reconciled docs" is therefore **not literally
  achievable without `git commit --amend`**, which is out of scope. The round
  was committed as **documentation + comment-only reconciliation** on top of
  `d8d617c`, and this discrepancy is recorded here rather than silently absorbed.

### 60.6 Verification

Real PostgreSQL 19 via the `pg-test-forward` container port (host `5433` →
`code-memory-postgres`); the password is redacted in this record.

1. `DATABASE_URL='postgres://code_memory:<password>@127.0.0.1:5433/online_chess_test' cargo test -p game-server --test schema`
   → **15 passed; 0 failed; 0 ignored; exit code 0**. The four new tests pass,
   and the pre-existing `games_lifecycle_result_check` still passes against the
   corrected `CHECK`.
2. `cargo clippy -p game-server --all-targets` → **exit code 0**, warnings only:
   19 dead-code warnings in the `game-server` library and manifest warnings for
   the unused `sqlx` and `serde_json` dependencies (both pre-existing, with the
   suggestion to move `sqlx` to `[dev-dependencies]`). No errors.
3. `cargo fmt --all --check` → **exit code 1**, with a **single** diff at
   `crates/game-server/tests/pg_probe.rs:77` (missing trailing newline) —
   **pre-existing** and **deliberately not modified** in this round, so the
   failure is unchanged from the baseline.

### 60.7 Preserved and not changed

- **Preserved verbatim:** OD-1 (Option A, transactional outbox); AM-1…AM-4;
  D-1…D-12; the §14 decisions #1–#7; the `result` enum; the lifecycle state set
  (`WaitingForPlayers`, `Ready`, `Active`, `Finished`, `Archived`); the
  single-transaction persist ordering; the M3.2 ↔ P3-M4 boundary; the outcome
  lattice and the Round 56–63 barrier/registry contract.
- **Not changed:** the migration file (beyond the already-delivered `CHECK`),
  `crates/game-server/src/repository/transition.rs`, any protocol or `.proto`
  file, any dependency or manifest, any CI configuration, and the leftover probe
  schemas in `online_chess_test` (not cleaned).
- **No new IC** is introduced.
- **P3-M3.2 is not claimed complete** and **remains NOT AUTHORIZED**; M2 and
  M4–M9 remain unauthorized.

### 60.8 Round history

Round 65 complete. **Documentation and constraint reconciliation only**,
recorded **within multiplayer.md rev. 11 / ADR-0005 rev. 5 with no revision
bump**. One new owner decision (**OD-12**) was approved by the owner on
2026-12-20 and applied in place; no prior decision was altered. The delivered
migration and its tests already satisfy OD-12 and were verified against real
PostgreSQL. **No `Finished → Archived` transition is implemented. No code,
dependency, migration, schema, `.proto`, or CI change beyond comment-only
reconciliations.** P3-M3.2 implementation remains unauthorized pending the
owner's review and approval of the corrected contract and implementation plan.
