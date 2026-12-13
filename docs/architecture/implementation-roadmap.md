# Implementation Roadmap

> Status: **Proposed — rev. 2** (post architecture review)
> Rules: one phase at a time (`prompts/02-phase-execution.md`); phases below
> deliberately separate **chess rules correctness**, **local play**,
> **server-authoritative multiplayer**, **authentication**, **AI opponent**,
> **platform hardening**, and **3D rendering**. The AI opponent is *not* a
> prerequisite for the first playable multiplayer MVP.

## Phase map

```text
P0 Foundation ─▶ P1 Chess core ─▶ P2 Local play (2D) ─▶ P3 Game-server base
                                                            │
P6 AI opponent (optional, post-MVP) ◀─ P5 Auth+PostgreSQL ◀─ P4 Multiplayer MVP ◀┘
        │                                                      (browser E2E = MVP gate)
P7 Platform hardening (desktop/mobile bundles, tickets)
P8 3D renderer + assets (Bevy gate)   [P9 backlog: Redis scale, extras]
```

MVP milestone = **end of P4**: two humans play a complete standard-chess
game online from two browsers, with reconnect. P5–P8 extend it.

---

## P0 — Workspace foundation and verification spikes

- **Objective:** the template workspace builds, lints, and tests on all
  targets; the two gating spikes run.
- **Scope:** workspace membership — **explicit list, not globs:**
  `members = ["packages/api", "packages/desktop", "packages/mobile",
  "packages/ui", "packages/web"]`. *Documented choice:* `crates/chess-core`
  currently has **no manifest**, and a `crates/*` glob would match a
  manifest-less directory (Cargo's glob behaviour there is an implementation
  detail we choose not to rely on) — so P0 lists the five existing packages
  explicitly, and each new crate (P1 `chess-core`, then `chess-models`,
  `game-server`) is appended as a one-line explicit entry **together with
  its manifest**. Then: `cargo fetch/build/check/test/fmt/clippy --workspace
  --all-targets`; first `Cargo.lock` committed; CI workflow (fmt, clippy,
  test, per-target check); GitHub Actions matrix linux/macos/windows +
  wasm32 target add; record `dx` version. **Spikes:** S-S1 shared-state
  injection (server function reads `consume_context` seeded by an axum route
  on the same `Arc`, via `DioxusRouterExt`); S-S2 cozy-chess compiles for
  wasm32-unknown-unknown in a scratch crate and passes startpos perft d4
  (rules-library candidate check — does not commit the dependency decision
  beyond P1).
- **Dependencies:** owner approval of ADR-0001/0003/0007 and the
  review-notes approval table.
- **Files/crates:** root `Cargo.toml` (members only), `.github/workflows/`,
  `docs/` notes. No application features.
- **Acceptance:** `cargo build/check/test/clippy --workspace` green on all
  targets; `dx check` green; lockfile committed; both spike write-ups
  recorded (pass/fail + evidence).
- **Tests:** template smoke tests only (no new domain code).
- **Risks:** dioxus 0.7.1 vs 0.7.10 resolution churn (ADR-0007 decides);
  S-S1 API mismatch ⇒ fall back to `dioxus-fullstack` internals or the
  axum-only server pattern (documented in review-notes.md).
---

## P1 — Chess core correctness

> **Status: COMPLETE (M1–M5, 2026-12-13)** — implemented, tested, and
> validated behind the ADR-0002 facade; evidence, actual test output,
> release perft results, and known limitations: [`PHASE_1_REPORT.md`](../../PHASE_1_REPORT.md).
> Scope notes below are the approved-plan text; two clarifications
> recorded during Phase 1: **PGN import/export is deferred entirely to
> Phase 5 (decision D4c)** — Phase 1 implements FEN, UCI, and SAN only;
> and dead-position recognition covers **only the four approved cases**
> (K–K, K+B–K, K+N–K, K+B–K+B same bishop color), explicitly **not**
> complete FIDE dead-position detection. The M5 aggregate is `ChessGame`
> (the pre-M5 `GameState` was removed without an alias); identity/seats/
> clocks remain deferred per D5a.

- **Objective:** `crates/chess-core` complete and provably correct behind the
  facade over the approved rules library (ADR-0002).
- **Scope:** facade types (`Position`, `Square`, `Piece`, `Color`, `Move`,
  `San`, `Uci`, FEN parse/print, `GameResult`, `GameStatus`, errors);
  **`GameHistory`** (Zobrist hashes per ply over the normalized
  `RepetitionKey` — multiplayer.md §5.7; halfmove/fullmove counters,
  repetition index); draw-rule policy (threefold/fifty-move are
  **claimable only** — current-position or intended-move claims; automatic
  fivefold/75-move/recognized FIDE 5.2.2 dead positions, **mate precedence
  over 75-move**);
  SAN/PGN import/export; `no_std`-safe surface; no Dioxus/async/IO deps.
- **Dependencies:** P0; ADR-0002 approval (library choice).
- **Files/crates:** `crates/chess-core/` (manifest + src + tests).
- **Acceptance:**
  - Perft **startpos**: d1=20, d2=400, d3=8,902, d4=197,281, d5=4,865,609
    **(reference: chessprogramming.org "Perft", CC BY-SA 3.0)**.
  - Perft **Kiwipete**, exact FEN
    `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`
    **(same source)**: d1=48, d2=2,039, d3=97,862, d4=4,085,603
    (d5=193,690,690 optional, CI-gated or nightly job).
  - Castling (all rights combos, through-check), en passant (incl. pinned
    ep), promotion (all pieces, capture-promo), FEN round-trips, SAN
    disambiguation, PGN round-trips.
  - Repetition: threefold/fivefold via `GameHistory` (not library status
    alone); 50/75-move; FIDE 5.2.2 dead positions (K v K, K+B v K, K+N v K,
    K+B v K+B same-colour) with **K+N+N v K NOT auto-drawn**;
    **test: 75th move delivers mate ⇒ mate wins**.
  - **Repetition identity** (`RepetitionKey` = placement + side to move +
    castling availability + en-passant availability only where a legal
    en-passant capture exists; multiplayer.md §5.7):
    - **castling**: identical placement/side/ep-availability but different
      castling availability ⇒ different keys (incl. rook shuttle
      out-and-back losing rights, then placement restored ⇒ **not** a
      repetition); castling rights held but castling not playable this
      turn (in/through check) ⇒ keys still equal (availability ≠ legality
      this turn);
    - **en passant**: FEN en-passant square recorded but no pawn can
      capture ⇒ key ignores it (positions equal); a legal en-passant
      capture exists ⇒ key carries the square (positions differing only
      there are **different**); en-passant capture pseudo-legal but illegal
      (pinned capturing pawn / discovered check on own king) ⇒ ignored
      (positions equal) — i.e. the FEN square is distinguished from a
      legally available capture;
    - **sanity**: side-to-move difference ⇒ different keys; halfmove/
      fullmove-counter-only difference ⇒ equal keys (fifty-move reads the
      halfmove clock separately).
  - **Draw-claim detection** (engine-level per multiplayer.md §5.7 —
    current-position and intended-move modes; simulated on a copy of
    `GameHistory`; FIDE §9.5):
    - threefold claim in the **current position** ⇒ detected/granted;
    - threefold intended-move detection: threshold met on the copy ⇒
      granted — and the **evaluation leaves the authoritative board
      unchanged** (the intended move is never applied on a grant, §9.5.2);
    - fifty-move claim in the **current position** (halfmove clock 100) ⇒
      granted; fifty-move intended-move detection crossing the threshold ⇒
      granted (board unchanged on evaluation);
    - **illegal intended move** detected ⇒ outcome B (no state change);
    - **claim by the wrong player** (not to move) detected ⇒ outcome B;
    - **failed current-position claim** detection ⇒ outcome C (no board
      change; no move);
    - automatic **fivefold** and **75-move** draws end the game without any
      claim;
    - **checkmate takes precedence over the 75-move rule** (75th move
      delivers mate ⇒ mate wins).
    (Protocol-level outcome flows A–D — event emission, persistent
    +2 min penalty ledger, `server_seq`/`pos_version`/`game_version`
    rules, operation-envelope atomicity, reconnect replay — are
    server-side and tested at **P3**.)
  - Facade boundary test: no third-party type appears in any public signature
    (`cargo public-api` or manual review gate).
- **Tests:** all of the above; perft run in CI (d5 startpos ≈ seconds).
- **Risks:** approved library gaps (e.g., PGN absent from cozy-chess ⇒
  facade implements PGN itself over SAN+history — scoped, not a blocker);
  perft d5 CI time budget.

## P2 — Local playable chess (2D)

- **Objective:** a human can play a full local game in the browser: 2D board,
  click-to-move + drag-and-drop, legal hints, promotion prompt, move list,
  new game / undo / board flip. No server, no accounts.
- **Scope:** `packages/ui` board stack (`BoardView`, `BoardController`,
  `MoveSource`, 2D DOM renderer per ui/AGENTS.md); local game mode wiring in
  `packages/web` (local play route); piece assets (bundled SVG); basic
  themes; responsive layout.
- **Dependencies:** P1 (rules + history), P0.
- **Files/crates:** `packages/ui`, `packages/web` (template views replaced),
  assets.
- **Acceptance:** complete local game plays to mate/draw in Chrome+Firefox;
  illegal moves rejected by chess-core (not UI logic); promotion dialog
  works all four pieces; drag + click parity; no rules logic outside
  chess-core (review gate).
- **Tests:** controller unit tests (intent → state transitions, rollback);
  component smoke tests; manual matrix.
- **Risks:** pointer-event edge cases on touch (deferred to P7); scope creep
  into online features (explicitly out).
---

## P3 — Game-server foundation (headless)

- **Objective:** authoritative game server works end-to-end with **no UI**:
  two scripted clients play a complete game over WebSockets.
- **Scope:** `crates/chess-models` (protocol envelopes, events, DTOs);
  `crates/game-server` (`GameRegistry`, `GameSession`, command pipeline
  §5.4, idempotency, clocks incl. recovery clamp + §9.5.3 penalty ledger,
  `EventSink`, file storage provider with operation-envelope appends,
  crash recovery/replay, ticket store); `packages/web` server
  composition root (custom axum router + `DioxusRouterExt` mount +
  `/ws/game` + `/healthz`); guest identity only (no accounts — anonymous
  session cookies); integration test harness.
- **Dependencies:** P1, P0; ADR-0001/0005/0006.
- **Files/crates:** `crates/chess-models`, `crates/game-server`,
  `packages/web` (server feature), `packages/api` (game server functions).
- **Acceptance:** integration + E2E suites green: auth matrix (cookie ok,
  ticket ok/replay/expired), full game to mate via two WS clients,
  reconnect with delta sync, server-restart recovery (snapshot resync +
  clock clamp), envelope-framing/recovery tests (multiplayer.md §7.3
  round-10 table: **class A** incomplete final envelope quarantined with
  file byte-for-byte unchanged; complete final envelope with bad CRC or bad
  JSON (class B), earlier-envelope corruption followed by valid records
  (class B/C), and valid-CRC chain inconsistency (class C) all fail the
  load with the file byte-for-byte unchanged and no writer/session created;
  valid log + partial tail recovers all prior ops but preserves the tail
  (class A); every acknowledged operation present after recovery;
  duplicate `op_id` idempotent/conflict cases), duplicate-cmd and evicted-dup
  tests, fsync-before-ack ordering test.
  **Draw-claim outcome flows (multiplayer.md §5.7, FIDE §9.5)** — version
  semantics per §5.2 (`server_seq` +1 per persisted event; `pos_version`
  = applied moves only; `game_version` = +1 per committed operation that
  changed non-position state, at most +1 per envelope):
  - **A** successful claim, **both modes** (current-position and
    intended-move; threefold and fifty-move): game ends as a draw;
    **board, castling rights, ep square, halfmove counter, history, and
    `pos_version` unchanged**; **no `move` event appended** — single
    terminal `draw_claimed` event (`server_seq` +1, `game_version` +1)
    with the intended move, if any, as metadata;
  - **B** inadmissible (illegal intended move / wrong player): `error`
    ack carrying the **current triple** (`current_server_seq`/
    `current_pos_version`/`current_game_version`, no `applied_*`, never
    incremented values), **no event appended** — `server_seq`,
    `pos_version`, `game_version`, and board all unchanged; client
    distinguishes rejected (B) from stale by error code and resyncs by
    delta only if the triple is ahead of its watermark (§5.5);
  - **C** failed current-position claim: only the `draw_claim_failed`
    record event; **no board change, `pos_version` unchanged**
    (`server_seq` +1, `game_version` +1); opponent +2 min via the penalty
    ledger;
  - **D** failed intended-move claim with a legal move: the move **is
    applied exactly once** (`move` event, `pos_version` +1 exactly once)
    + `draw_claim_failed` record event, persisted as **one operation
    envelope** with consecutive `server_seq` values (+2 total,
    `game_version` +1); opponent +2 min via the penalty ledger;
  - `server_seq` advances by exactly 1 for **every** persisted event
    across a mixed-operation game (moves, claims A/C/D, record events,
    `clock_penalty_applied`), gapless and monotonic;
  - **clock-penalty deferral**: claim/outcome C-D penalties recorded with
    clocks disabled stay `pending` in the ledger across restart, replay,
    and reconnect (snapshot carries the ledger); enabling clocks catches
    up via persisted `clock_penalty_applied` events **exactly once**
    (second restart does not re-apply; crash mid-catch-up resumes the
    still-pending suffix only; resubmitted claim `cmd_id`s — in-session
    cache or rebuilt-on-recovery index — never mint a second penalty);
    no-clock games record `waived_no_clock` (documented MVP deviation,
    multiplayer.md §5.7);
  - **outcome-D crash recovery at every boundary** (multiplayer.md §7.3):
    crash before persist / mid-envelope (**class A**: incomplete
    trailing framed record preserved whole, game quarantined, or uncommitted tx) ⇒
    neither event visible, claim re-submittable; crash after persist before ack / after
    ack ⇒ both events recovered, ack loss loses nothing, duplicate
    resubmission cannot re-apply the move;
  - reconnect (delta and snapshot paths) reproduces each outcome's exact
    event flow and result, with identical `pos_version`/`game_version`/
    penalty-ledger state after recovery as in live folding (snapshot
    `as_of_server_seq` on an envelope boundary).
- **Tests:** multiplayer.md §10 integration + E2E rows.
- **Risks:** axum WS under `dx serve` proxying (P0 spike mitigates);
  file-provider fsync latency (accepted, per ADR-0005).

## P4 — Multiplayer MVP (playable, 2D, browser E2E)

- **Objective:** **MVP milestone** — two humans play a complete standard
  game online from two browsers, with reconnect and resync.
- **Scope:** online lobby (create/join by link/code, spectator join),
  `GameConnection` client state machine in `packages/ui`, online board mode
  wired to the WS pipeline (optimistic apply + rollback), clocks displayed,
  resign/draw-agreement, **browser E2E suite** (two contexts, full game,
  refresh-reconnect); minimal guest profile display.
- **Dependencies:** P2 (board stack), P3 (server).
- **Files/crates:** `packages/ui`, `packages/web`, `packages/api`.
- **Acceptance:** two browsers play to checkmate; refresh mid-game resumes
  via `hello.last_seq` (delta path); clock expiry ends the game correctly on
  both sides; opponent disconnect shows grace/pause and resumes; **browser
  E2E green in CI** (headless Chromium, two contexts).
- **Tests:** multiplayer.md §10 (browser E2E row) + controller rollback
  tests.
- **Risks:** optimistic-move divergence handling; WS cookie behavior in the
  dev proxy (P0 spike); E2E flakiness (deterministic seeds, health gates).

## P5 — Authentication and accounts (PostgreSQL)

- **Objective:** registered accounts, secure sessions, durable production
  storage — without changing the protocol.
- **Scope:** Argon2id credentials, registration/login/logout, guest→user
  upgrade path, session repository; PostgreSQL provider + SQLx migrations +
  `.sqlx` offline data; export/import tooling (file↔PG, checksummed,
  dry-run); provider-switch safety tests.
- **Dependencies:** P3 (repos exist), P4 (product value).
- **Files/crates:** `packages/api` (auth server functions),
  `crates/game-server` (PG adapter, migrations, tooling), `packages/ui`
  (auth screens).
- **Acceptance:** register→login→play→relog→game history persists; session
  revocation works; WS upgrade works via cookie and via ticket; migration
  tool dry-run + checksum report verified on a fixture dataset; provider
  refuses foreign layout (negative test).
- **Tests:** auth unit/integration, session lifecycle, PG adapter parity
  tests (same suite runs against file and PG).
- **Risks:** sqlx offline mode friction; migration drift (single source:
  checked-in migrations only).
---

## P6 — AI opponent integration (post-MVP, optional capability)

- **Objective:** a human can play against the computer at selectable
  difficulty, server-side (ADR-0008).
- **Scope:** project-owned `Engine` abstraction in `game-server`
  (`ai-opponent` module: spawn/supervise Arasan UCI child process, request/
  response, timeouts, kill/restart, difficulty mapping); AI-seated game
  mode (server plays the AI seat through the normal command pipeline);
  engine binary provisioning docs (per-OS); legality re-validation of AI
  moves against the server move set.
- **Dependencies:** P4 (MVP); ADR-0008 approval; Arasan binary available on
  the deployment host (Linux server verified first).
- **Files/crates:** `crates/game-server` (module), `packages/ui` (AI mode
  toggle, difficulty picker), `packages/api` (settings).
- **Acceptance:** AI game plays to a finished result at 3 difficulty levels;
  engine crash mid-game ⇒ session survives (engine recycled, move still
  legal or game recoverable); AI move always passes server legality
  validation (fuzz test over generated positions); no engine dependency
  leaks into `chess-core` (dependency-graph check).
- **Tests:** engine-protocol unit tests (fake UCI peer), supervision tests
  (kill/timeout/restart), legality fuzz, integration AI game.
- **Risks:** Arasan resource use under concurrency (pool sizing, per-game
  caps); UCI protocol stalls (timeouts + recycling); difficulty tuning.
  *Not* an MVP prerequisite — MVP ships human-vs-human only.

## P7 — Platform hardening (desktop / Android / iOS)

- **Objective:** the same app ships on desktop and mobile bundles with
  reliable networking.
- **Scope:** `dx bundle` pipelines per platform; WebView cookie-behavior
  spike per platform ⇒ cookie vs ticket path decided per target (P0
  evidence + P7 spike); WS reconnect across WebView sleep/
  background; touch pointer-event polish; mobile asset/bundle sizing;
  iOS build on macOS runner; macOS signing notes.
- **Dependencies:** P4 (product), P5 (accounts if cookies are weak).
- **Files/crates:** `packages/desktop`, `packages/mobile`, `packages/ui`
  (platform-conditional connection code), CI bundle jobs.
- **Acceptance:** Android APK installs and plays a full online game; iOS
  bundle builds and plays (macOS runner); desktop Linux + Windows bundles
  play; reconnect-after-background works on both mobile OSes; ticket path
  exercised where cookies fail.
- **Tests:** platform manual matrix (recorded); E2E suite re-run against
  bundled webview where feasible.
- **Risks:** iOS toolchain/signing; WebView cookie semantics per OS;
  bundle size.

## P8 — 3D renderer and assets (post-MVP)

- **Objective:** optional Bevy 3D board behind the renderer seam, with the
  2D renderer permanently retained as fallback.
- **Scope:** **gate spike:** Bevy 0.20 embedded in a Dioxus web component on
  wasm32 (pointer drag in Chrome/Firefox/mobile Safari; frame budget on
  mid-range mobile); if passed: `renderer-3d` feature in `packages/ui`,
  GLB asset pipeline (server-side validation, on-demand download + cache),
  SVG piece-set import with server-side sanitization; per-platform 3D
  opt-in.
- **Dependencies:** P4+ (any phase ≥ P4); gate spike green.
- **Files/crates:** `packages/ui` (feature-gated), assets, server asset
  routes.
- **Acceptance:** 3D board plays a full game with identical `MoveSource`
  semantics; 2D fallback selectable everywhere; degradation rule documented
  (3D desktop-first if mobile gate fails).
- **Tests:** seam contract tests run against **both** renderers; gate-spike
  write-up; manual browser matrix.
- **Risks:** Bevy↔Dioxus wasm embedding (the whole phase is gated on it);
  bundle size; mobile GPU budget.

## P9 — Backlog (not scheduled)

Redis presence/matchmaking scale-out (multiplayer.md §9 seams), cross-node
relay, player ratings, correspondence controls, chat, spectator features,
analysis board (engine-backed), i18n. Each is promoted to a phase only with
its own acceptance criteria.

---

## Cross-phase rules

- Every phase ends with: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --all-features`,
  `cargo test --workspace`, `dx check` (where applicable) — all green.
- One phase (or one bounded milestone) per execution
  (`prompts/02-phase-execution.md`).
- Approval gates: **P0** requires ADR approvals (0001–0008, review-notes
  table); **P1** requires the ADR-0002 library decision specifically;
  **P6** requires the ADR-0008 engine decision specifically. Neither
  licensing decision may be assumed from earlier documents.
- The browser E2E multiplayer test is a **P4 (MVP) gate**, not deferred to a
  later phase; P7 re-runs it against bundled WebView targets where feasible.
  **P6** requires ADR-0008.