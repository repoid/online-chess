# Implementation Roadmap

> Status: **Proposed — rev. 11** (Round 55, 2026-12-19 — **documentation
> only; no implementation authorized**: the owner approved five decisions for
> the P3-M3.2 persistence/outbox contract — **OD-1 Option A (transactional
> outbox)** plus **AM-1…AM-4** — recorded in ADR-0005 **rev. 5** (§13) and
> multiplayer.md **rev. 11** (§7.3 DDL, §7.3d, §14A **D-12**, §14B); the
> finalized implementation plan is `docs/architecture/plans/
> p3-m3.2-postgres-outbox.md`; **M3.2 stays NOT AUTHORIZED** pending owner
> review and approval of that plan. **Round 56 corrections, 2026-12-19 —
> *within rev. 11, no revision bump, no owner decision changed*:** five
> contract-detail corrections (completion barrier, claim-token read-back
> fencing, delivered watermark, per-connection delivery contract, and
> "the outbox is not an event log") recorded in ADR-0005 rev. 5 §13,
> multiplayer.md rev. 11 §6.4/§6.5/§7.3d/§7.4/§14A D-12, and the plan;
> **M3.2 stays NOT AUTHORIZED** pending owner review and approval of the
> corrected contract and plan. **Round 57 corrections, 2026-12-19 —
> *within rev. 11, no revision bump, no owner decision changed*:** two
> contract-detail corrections (the channel drain interface — `take_one`/
> `resolve_all` replacing `take_all` — and watermark-only eligibility,
> withdrawing the "exclude an already-delivered row" rule) recorded in
> ADR-0005 rev. 5 §13, multiplayer.md rev. 11 §6.4/§7.4, and the plan
> (§3.2/§3.3/§3.4/§7.3/§8.3/§8.3a/§9.2/§14); **M3.2 stays NOT AUTHORIZED**
> pending owner review and approval of the corrected contract and plan.
> **Round 58 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** three contract-detail corrections (retry ordering
> via the one-outstanding-message invariant, disconnect vs writer-termination
> classification, and race-free writer wake-up) recorded in ADR-0005 rev. 5
> §13, multiplayer.md rev. 11 §6.4/§7.4, and the plan
> (§2.6/§3.3/§3.4/§7.2/§8.1/§8.3/§8.3a/§9.2/§14); **M3.2 stays NOT
> AUTHORIZED** pending owner review and approval of the corrected contract and
> plan.
> **Round 59 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** one contract-detail correction — under the
> concurrent-worker reclaim overlap, an in-flight message failing while a
> same-row reclaim duplicate is queued is resolved by the writer's row-identity
> drain continuation (R59-2), the invariant wording distinguishes queued from
> in-flight messages per channel (R59-1), and the barrier aggregates outcomes
> per `(row, connection)` (R59-3) — recorded in ADR-0005 rev. 5 §13,
> multiplayer.md rev. 11 §6.4/§7.4, and the plan
> (§2.7/§3.3/§3.4/§7.2/§8.3/§8.3a/§9.2/§14); **M3.2 stays NOT
> AUTHORIZED** pending owner review and approval of the corrected contract and
> plan.
> **Round 60 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** two gaps in the Round 59 contract detail are
> closed — the per-`(row, connection)` aggregation rule now names its **shared
> mechanism**, a process-local `PairCompletionRegistry` owned by the game's
> outbox dispatcher, with a durable (database-coordinated) variant evaluated
> and rejected (R60-1), and the concurrent-worker reclaim overlap is stated to
> hold same-row duplicates with **no finite maximum** (unbounded in the worst
> case) with **bound-independent** correctness (R60-2) — recorded in ADR-0005
> rev. 5 §13, multiplayer.md rev. 11 §6.4/§7.4, and the plan
> (§3.1/§3.3/§3.4/§6.2/§7.2/§8.3/§8.3a/§9.2/§14); **M3.2 stays NOT
> AUTHORIZED** pending owner review and approval of the corrected contract and
> plan).
> **Round 61 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** two races inside the Round 60 `PairCompletionRegistry`
> contract are closed — the barrier wake-up protocol is corrected to
> **enable-before-read** with an edge-hint/authoritative-state re-read (R61-1),
> and entry retirement is corrected to **merge-if-present / drop-if-absent** with
> **registration as the sole creator of entries** (R61-2), plus twelve required
> interleaving tests (R61-3) — recorded in ADR-0005 rev. 5 §13, multiplayer.md
> rev. 11 §6.4/§7.3d/§7.4, and the plan
> (§2.9/§3.1/§3.3/§3.4/§6.2/§7.2/§8.3/§8.3a/§9.2/§14/§16); **no new IC**;
> **M3.2 stays NOT AUTHORIZED** pending owner review and approval of the
> corrected contract and plan.
> **Round 62 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** the Round 61 barrier wake-up **protocol** is
> corrected against **Tokio 1.54.2** (`Cargo.lock` pins it; the IC-5 verification
> step is discharged). `Notified` is **`!Unpin`** and `Notified::enable()`
> requires a `Pin<&mut Notified>`; `changed.notified()` **creates** the future and
> Tokio guarantees it receives every `notify_waiters()` call made **after
> creation** even before it is polled or enabled; `enable()` registers the future
> for **`notify_one()` only** and is **not required** for `notify_waiters()`; a
> completed future is **fused** and cannot be reused; and there is **no
> `Notified::disable()`** — unregistration happens on **drop** (R62-1). The
> protocol is renamed **"create-before-read"** (R62-2): create and `tokio::pin!`
> a **fresh** `Notified` before the aggregate read on every iteration, `enable()`
> only when the strategy also uses `notify_one()`, re-read after every wake-up,
> and hold **no lock across the create, the read, or the await**. R61-3 wording is
> corrected and **ten planned-not-executed implementation-level tests** are added
> to plan §14 (R62-3) — recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11
> §6.4/§7.3d/§7.4, and the plan
> (§2.10/§3.1/§3.3/§8.3a/§9.2/§14/§16); **the no-lost-wakeup guarantee is not
> weakened, no new IC**; **M3.2 stays NOT AUTHORIZED** pending owner review and
> approval of the corrected contract and plan.
> **Round 63 corrections, 2026-12-19 — *within rev. 11, no revision bump, no
> owner decision changed*:** the completion barrier's **wait condition** is
> reconciled with the Round 56 rule that `Failed` is **non-terminal and blocks
> the mark**. The barrier waits while **any aggregate is non-terminal
> (`Pending` or `Failed`)** — `N ≠ ∅` — **not** "while the aggregate is still
> `Pending`" (R63-1); plan §7.2 now defines four mutually exclusive states
> (satisfied / waiting on `Pending` / waiting on `Failed` / wait bound exceeded),
> and a `Failed` aggregate therefore does **not** end the wait — it leaves the
> barrier waiting, bounded by IC-9, for an overlapping retry to merge
> `Written`/`Disconnected` into the **same** entry. The mark predicate is
> collapsed to a **single** condition `N = ∅` (**R63-2**), and registration over
> an existing `Failed` entry is a **no-op** — never reset to `Pending`
> (**R63-3**). **Ten planned-not-executed barrier state-machine tests** are
> added to plan §14 plus one new interleaving sequence in plan §8.3a — recorded
> in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 §6.4/§7.3/§7.4, and the plan
> (§2.11/§3.1/§3.3/§6.2/§7.2/§8.3a/§10/§14/§16); **the outcome lattice, R59-3,
> R60-1, R60-2, R61-1/R61-2 and the R62 create-before-read protocol are
> unchanged, no new IC** (IC-9 now governs both waiting states); **M3.2 stays
> NOT AUTHORIZED** pending owner review and approval of the corrected contract
> and plan.
> **Round 65 owner-approved amendment, 2026-12-20 — *within rev. 11, no
> revision bump*:** one **new** owner decision, **OD-12**, amends the
> lifecycle/result invariant to `lifecycle_state IN (Finished, Archived) ⇔
> result IS NOT NULL` — `Finished` requires a result; the non-terminal states
> (`WaitingForPlayers`, `Ready`, `Active`) require `result IS NULL`; **archival
> is a post-finish transition that retains the original result** and never
> creates, clears, or changes one; the `result` enum is unchanged. A SQL
> `CHECK` enforces the relationship and the application transition logic
> preserves it. Recorded in **multiplayer.md rev. 11** (§5.1, §5.3, §7.3, §7.4,
> §7.7, §7.8, §8.3 and new **§14C**), **ADR-0005 rev. 5**, and
> `overview.md` §4/§8. **OD-1, AM-1…AM-4, D-1…D-12 and the §14 decisions #1–#7
> are preserved verbatim.** The corrected `CHECK` was already delivered in
> `d8d617c` (`crates/game-server/migrations/0001_init.sql` line 18 plus four
> real-PostgreSQL tests in `crates/game-server/tests/schema.rs`); this round is
> **documentation and constraint reconciliation only** — no migration rewrite,
> no second migration, **no `Finished → Archived` transition implemented**, and
> **P3-M3.2 remains NOT AUTHORIZED** and is not claimed complete.
> Builds on rev. 10 (Round 49, 2026-12-16 —
> **documentation
> only; no implementation authorized**: the owner approved two narrowly
> scoped P3-M3 persistence-contract amendments — recorded in ADR-0005
> **rev. 4** (§11: repository-generated `GameId` + invitation token with a
> recoverable original creation result; §12: durable pending-draw-offer
> state with restart reconstruction) and multiplayer.md **rev. 10** (new
> §5.5 rule 10, §6.2 durability note, §7.2–§7.7/§8.2/§8.8/§9.6
> amendments, new §14A **D-11**; D-3/D-5/D-9 amended in place — all
> approved 2026-12-16, round 49). Dependencies updated to **ADR-0005
> rev. 4** (preserving the full approved rev. 3 history) plus **D-11**;
> P3-M3.1 (commit `8341afd`, 2026-12-16) and P3-M3.1b (commit
> `9ec0761d332beaa09774e215697849dbc30e0d3e`, 2026-12-16) are **accepted**
> following owner review; M3.2 stays **NOT AUTHORIZED**. Builds on rev. 9 (Stage 3.0 P3-M3 persistence design
> finalization, 2026-12-15: P3-M3 restructured into a gated milestone
> breakdown **M3.0–M3.5** (design/contract approval → persistence types +
> repository abstraction → PostgreSQL adapter + migrations → file adapter +
> restart recovery → registry integration → integration/concurrency/failure/
> recovery acceptance); dependencies updated to **ADR-0005 rev. 3 approval**
> plus the §14A decisions **D-6…D-10** (durable ack representation,
> rejected-command policy, file-adapter CreateGame idempotency, repository
> transaction ownership, raw payload-hash storage — all **owner-approved
> 2026-12-15**, round 45, together with ADR-0005 rev. 3 and D-3);
> real-PostgreSQL
> integration testing pinned as a P3-M3 acceptance requirement (multiplayer.
> md §12.1); no milestone is authorized by the design stage — builds on
> rev. 8 (Stage 2.8 invitation-recovery cryptography and idempotency-
> contract finalization, with Stage 2.9 amendments)
> — **P3-M1 complete (2026-12-14); P3-M2 complete (2026-12-15); P3-M3.1
> and P3-M3.1b accepted (2026-12-16); P3-M3.2…M4 not started.** The
> authoritative server contract is
> [multiplayer.md](multiplayer.md) rev. 11; this roadmap sequences it. Rules:
> one phase (or one bounded milestone) at a time
> (`prompts/02-phase-execution.md`); phases below deliberately separate
> **chess rules correctness**, **local play**, **server-authoritative
> multiplayer**, **authentication**, **AI opponent**, **platform
> hardening**, and **3D rendering**. The AI opponent is *not* a
> prerequisite for the first playable multiplayer MVP.

## Phase map

```text
P0 Foundation ─▶ P1 Chess core ─▶ P2 Local play (2D) ─▶ P3 Game-server base
                                         M1 models/protocol ▶ M2 app
                                         foundation ▶ M3 persistence ▶
                                         M4 transport
P6 AI opponent (optional, post-MVP) ◀─ P5 Auth provider ◀─ P4 Multiplayer MVP ◀┘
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
  "packages/ui", "packages/web"]`. *Documented choice:* a `crates/*` glob
  was not relied on (Cargo's glob behaviour around manifest-less directories
  is an implementation detail we choose not to rely on) — so P0 lists the
  five existing packages explicitly, and each new crate is appended as a
  one-line explicit entry **together with its manifest**. *(Historical
  note: the manifest-less `crates/chess-core` state described here ended
  during Phase 0 itself — the manifest and workspace membership landed in
  commit `3b1d545`; the facade implementation followed in P1. Forward
  crates follow the same rule: `chess-models` + `chess-protocol` at P3-M1,
  `game-server` at P3-M2.)* Then: `cargo fetch/build/check/test/fmt/clippy --workspace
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
> recorded during Phase 1: **PGN import/export is deferred entirely
> (decision D4c) and located in the P9 backlog** — the former "Phase 5"
> pointer is obsolete, P5 is now the auth-provider phase — Phase 1
> implements FEN, UCI, and SAN only;
> and dead-position recognition covers **only the four approved cases**
> (K–K, K+B–K, K+N–K, K+B–K+B same bishop color), explicitly **not**
> complete FIDE dead-position detection. The M5 aggregate is `ChessGame`
> (the pre-M5 `GameState` was removed without an alias); identity/seats/
> clocks remain deferred per D5a. Draw-claim **protocol** semantics were
> re-specified in multiplayer.md §5.6 (rev. 5; the FIDE §9.5.3 penalty ledger
> is dropped with clocks); the engine-level claim *detection* below is
> unchanged, and server-side claim handling is tested at **P3-M2** per the
> current contract.

- **Objective:** `crates/chess-core` complete and provably correct behind the
  facade over the approved rules library (ADR-0002).
- **Scope:** facade types (`Position`, `Square`, `Piece`, `Color`, `Move`,
  `San`, `Uci`, FEN parse/print, `GameResult`, `GameStatus`, errors);
  **`GameHistory`** (Zobrist hashes per ply over the normalized
  `RepetitionKey` — multiplayer.md §5.6; halfmove/fullmove counters,
  repetition index); draw-rule policy (threefold/fifty-move are
  **claimable only** — current-position or intended-move claims; automatic
  fivefold/75-move/recognized FIDE 5.2.2 dead positions, **mate precedence
  over 75-move**);
  SAN import/export (**PGN import/export deferred to the P9 backlog**,
  decision D4c — not in P1 scope); `no_std`-safe surface; no
  Dioxus/async/IO deps.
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
    disambiguation (**PGN round-trips deferred to the P9 backlog per D4c —
    not an acceptance requirement here**).
  - Repetition: threefold/fivefold via `GameHistory` (not library status
    alone); 50/75-move; FIDE 5.2.2 dead positions (K v K, K+B v K, K+N v K,
    K+B v K+B same-colour) with **K+N+N v K NOT auto-drawn**;
    **test: 75th move delivers mate ⇒ mate wins**.
  - **Repetition identity** (`RepetitionKey` = placement + side to move +
    castling availability + en-passant availability only where a legal
    en-passant capture exists; multiplayer.md §5.6):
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
  - **Draw-claim detection** (engine-level per multiplayer.md §5.6 —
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
    (Protocol-level claim handling — granted/inadmissible evaluation
    (`CommandAck::DrawClaimResult`, §5.6), version bump, transaction
     atomicity, reconnect resync — is server-side and tested at **P3-M2**
     per multiplayer.md (rev. 6; §5.6 semantics introduced at rev. 5). The
     rev. 2 outcome-A–D flows, +2 min penalty
    ledger, and three-version rules are superseded — multiplayer.md §1.2.)
  - Facade boundary test: no third-party type appears in any public signature
    (`cargo public-api` or manual review gate).
- **Tests:** all of the above; perft run in CI (d5 startpos ≈ seconds).
- **Risks:** approved library gaps (PGN absent from cozy-chess is **moot
  for P1** — PGN import/export is deferred to the P9 backlog per D4c; if
  ever promoted, the facade would implement PGN itself over SAN+history);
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

## P3 — Game-server foundation (headless) — milestones M1–M4

> Contract: [multiplayer.md](multiplayer.md) **rev. 11** (authoritative;
> Round 55 P3-M3.2 outbox contract finalization, with **Round 56 contract-
> detail corrections recorded within rev. 11 on 2026-12-19** — completion
> barrier, claim-token read-back fencing, delivered watermark, per-connection
> delivery contract, and "the outbox is not an event log"; **no owner decision
> changed**; rev. 4's owner-approved decisions are preserved in its
> §14/§15; all §14A decisions D-1…D-12 and
> §14B AM-1…AM-4 approved — D-6…D-10 approved 2026-12-15 (round 45), D-11
> and the D-3/D-5/D-9 in-place rev. 4 amendments approved 2026-12-16
> (round 49), D-12 and AM-1…AM-4 approved 2026-12-19 (round 55)). Milestone IDs `P3-M1…P3-M4` are the
> canonical server-milestone labels already referenced by multiplayer.md
> (§4.6, §9.5, §12.1) and by ADR-0005 / ADR-0009; see
> [Milestone mapping](#milestone-mapping-rev-2--rev-3) for how the rev. 2
> monolith phase and the provisional Phase-2 task labels (P2-1…P2-3) map
> onto them. **No competing roadmap is introduced.**
> Status: **P3-M1 complete (2026-12-14); P3-M2 complete (2026-12-15)** —
> `crates/chess-models` and `crates/chess-protocol` landed (see the P3-M1
> completion note) and `crates/game-server` landed (see the P3-M2
> completion note); P3-M3.1 (commit `8341afd`) and P3-M3.1b (commit
> `9ec0761`) **accepted** 2026-12-16 (Round 52); P3-M3.2…
> M4 not started. Each milestone begins only with
> the approvals listed under
> Cross-phase rules.

- **Objective:** authoritative game server works end-to-end with **no UI**:
  two scripted clients play a complete game over WebSockets, persisted
  transactionally in PostgreSQL, with reconnect and snapshot resync.
  Out of scope entirely (§13): clocks, spectators, chat, matchmaking
  service, Redis.

### P3-M1 — Models & protocol crates

> **Completed 2026-12-14.** `crates/chess-models` (pure-data DTOs: ID
> newtypes, lifecycle/seat/result enums, `PlayerSeat`, `PendingDrawOffer`,
> `ClaimableDraws`, `GameSnapshot`, the eleven `Command`s, `MoveAcceptance`
> / `GameEvent`, the §10 error taxonomy, and the redacting `InvitationToken`
> newtype) and `crates/chess-protocol` (`chess.v1` `.proto` — envelopes, all
> eleven client commands, `Snapshot`, `CommandAck`/`GameEvent` payloads,
> §10 error enums; prost-generated types committed at
> `crates/chess-protocol/src/gen/`; `build.rs` gated by
> `PROTOC_REGENERATE=1` with the `libprotoc 37.0` version check).
> Timestamps are RFC 3339 strings in both the models and the protocol
> (the §2 allow-list excludes date/time crates). Round-trip,
> compatibility-rule (§4.5), and dependency-direction tests green; the
> §9.6 invitation-token rule is enforced at compile time by trybuild
> compile-fail fixtures (`crates/chess-models/tests/ui/`);
> protoc pinned in `docs/protobuf-build.md`; CI protobuf-check job in
> `.github/workflows/ci.yml`. `GameSummary`, `GameRecord`, and
> `ConnectionId` are deferred (no contract-fixed shape — the Stage 2.5
> reconciliation assigns ownership, **approved as §14A D-3 on 2026-12-15**:
> `GameSummary`/
> `GameRecord` → `chess-models` at P4/P3-M3, `ConnectionId` →
> `game-server`; round 45);
> the §5.1/§5.3 `CancelGame` documentation inconsistency is flagged for
> P3-M2 (resolved via §14A D-1 — **approved 2026-12-15**, ref `0a3ddab`;
> landed at P3-M2).
> Issuance/verification/consumption of the invitation token, version
> negotiation logic, and all conversions remain P3-M2.

- **Scope:** `crates/chess-models` — pure-data DTOs only (`GameId`,
  `PlayerId`, lifecycle state, seat/color, draw-offer state, game summary,
  snapshot); **no `chess-core` dependency** (multiplayer.md §2 rule 1;
  conversion lives in `game-server`, ADR-0003 wiring rules).
  `crates/chess-protocol` — `.proto` definitions (`ClientMessage`/
  `ServerMessage` oneofs, §4.2 — including `CreateGame { color }` with
  creator-chosen color, White default, and `JoinGame { game_id,
  invitation_token }`, §4.2/§5.2/§9.6), `prost-build` in `build.rs`,
  committed generated types, versioning rules §4.5; build documentation
  pinning the required `protoc` version (§4.6 — owner-approved decision
  #2: pin the latest stable `protoc` at P3-M1 start, record the exact
  version in the build doc, enforce it in CI; no version is chosen in this
  documentation stage).
- **Timing note (round 14; resolved round 19):** the invitation-secret
  shape had to be decided **before** the `.proto`/`chess-models`
  definitions were finalized — **resolved**: owner-approved decision #5
  (2026-12-14, multiplayer.md §9.6/§14) adopts a separate high-entropy,
  single-use invitation token; `game_id` remains the lookup identifier,
  not the join secret. This milestone defines the shapes (the
  `InvitationToken` newtype in `chess-models`, the `invitation_token`
  fields in the protocol); issuance, verification, and single-use
  semantics are implemented in P3-M2 server logic; lobby integration
  remains P4.
- **Dependencies:** P0, P1; ADR-0003 rev. 3 + ADR-0006 rev. 4 — both
  **Approved 2026-12-14** (explicit project-owner approval); the
  architecture-decision gate for P3-M1 is **satisfied**.
- **Acceptance:** workspace builds with `protoc` present (dev + CI);
  Protobuf round-trip + compatibility-rule tests green (§12 row 1);
  dependency-direction check green (`chess-models` has no internal deps;
  `chess-protocol` has no internal deps); CI **protobuf-check** job green
  (generated code matches `.proto`; wrong/missing `protoc` fails the job).
- **Exclusions:** no server logic, no persistence, no transport, no
  `chess-core` re-export or rule re-implementation.

### P3-M2 — Application foundation (game-server, in-memory)

> **Completed 2026-12-15.** `crates/game-server` landed: `GameRegistry`
> applying the §8.2 pipeline in the normative order (idempotency lookup →
> per-game keyed-mutex lock → post-lock re-lookup → membership → lifecycle
> → turn/legality/app-state → `expected_version` → transition → publish
> after commit; lock order game → registry), D-5 invitation tokens (256-bit
> CSPRNG, URL-safe base64 without padding, SHA-256
> `"chess.invitation-token.v1"` hash-only storage-boundary shape, atomic
> single-use consumption, non-consumption on failure), D-4 version
> negotiation (major 1 pin, minor skew accepted, major mismatch terminal;
> `PROTOCOL_MINOR = 1` after the additive D-1/D-2 bump), D-1 `CancelGame`,
> D-2 `CommandAccepted` + the ten lifecycle/state `GameEvent` variants with
> `command_id` + post-transition `version` on every ack, the ADR-0009
> `SessionVerifier` abstraction with the `dev-auth`-gated in-memory
> implementation, §10 error-taxonomy mapping, and terminal-move `Snapshot`
> delivery. Acceptance matrix green: lifecycle (9 tests), error mapping
> (8), idempotency/concurrency (5), wire protocol (12 + 1 `dev-auth`-gated)
> plus the `dev-auth` verifier suite; all workspace gates pass
> (`cargo fmt --all --check`,
> `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
> `cargo test --workspace`, `cargo test -p game-server --features
> dev-auth`) and the committed generated code matches the pinned protoc
> 37.0. Implementation record, interpretations, and out-of-scope lint
> fixes: review-notes.md round 30 (`## 35.`).

- **Scope:** `crates/game-server` skeleton: `GameRegistry`, per-game
  session task, command pipeline application logic (§8.2 steps 2–9:
  idempotency lookup, serialization point, post-lock idempotency
  re-lookup, membership, lifecycle, turn/legality, expected-version),
  where the §8.2 step-4 serialization point is the **per-game keyed
  mutex (or equivalent) of §8.6/§8.7 — a process-local mechanism, not a
  PostgreSQL row lock**; the 13-step ordering is preserved and only the
  step-4 mechanism differs from P3-M3. No PostgreSQL locking and no
  durable persistence at this milestone (those land in P3-M3); lifecycle
  state machine §5.1 (`WaitingForPlayers → Ready → Active → Finished →
  Archived`), seats/participation §5.2 (exactly two seats; disconnect
   never forfeits), draw-offer application state §5.5 (offers/cancel/accept/
   decline by seated players only, no expiry, accepted move cancels pending
   offer; **decline clears the pending offer and increments the version by
   exactly 1 — Stage 2.7, multiplayer.md §5.5 rule 9**), draw-claim
   evaluation §5.6 (granted/inadmissible; automatic
  draws), single monotonic game version §6.1, typed error taxonomy §10
  (stable set: `UNAUTHENTICATED`, `NOT_AUTHORIZED`, `GAME_NOT_FOUND`,
  `GAME_FULL`, `SEAT_TAKEN`, `GAME_NOT_ACTIVE`, `NOT_YOUR_TURN`,
  `STALE_VERSION`, `ILLEGAL_MOVE`, `DUPLICATE_COMMAND`,
  `DRAW_OFFER_NOT_PENDING`, `INVALID_COMMAND`,
  `PROTOCOL_VERSION_UNSUPPORTED`, `INTERNAL_ERROR`), chess-core
  integration + **all** model↔core↔protocol conversions (§2 rule 3),
  `security` module with the `SessionVerifier`/`AuthProvider` abstraction
  (§9.1) plus the in-memory dev/test implementation behind a dev/test
   feature (§9.3), seeded test players (dev/test only — in-memory, not
   persisted across restarts, owner-approved decision #6), in-memory
     repository implementation for tests. **Invitation-token logic**
     (owner-approved decision #5, multiplayer.md §9.6; P3-M2 scope bounded
     by the Stage 2.5 reconciliation — multiplayer.md §14A D-5, **updated
     in place by Stage 2.6**): issuance
     on `CreateGame` (**32 random bytes / 256 bits**, ≥128-bit CSPRNG
     floor, **URL-safe base64 without padding** for shareable join links),
     verification
     and single-use consumption on `JoinGame` (**bearer** model — bound to
     `game_id` + the seat/join operation; *possession* authorizes an
     otherwise eligible authenticated **unseated** presenter; wrong-seat is
     not a distinct rejection — the free seat is claimed, already-seated /
     full-game presenters hit the ordinary seat rules `SEAT_TAKEN` /
     `GAME_FULL` / lifecycle `GAME_NOT_ACTIVE`; consumption **atomic with
     successful seat
     assignment**; failed validation or failed seat assignment must **not**
     consume a valid token; invalid / consumed / lifecycle-expired /
     wrong-game token ⇒ `NOT_AUTHORIZED` / `invalid_invitation` with no
     oracle; raw value never in logs/errors/snapshots/events — runtime
   redaction audit on top of the P3-M1 compile-time guarantee), and
      creator-selected color with White default (§4.2/§5.2).
      **CreateGame idempotency** (Stage 2.7, multiplayer.md §8.8 —
      proposed): a `create_requests` record keyed by
      `UNIQUE (player_id, command_id)` (in-memory map at this milestone),
      with a recovery-only encrypted token element (in-memory at P3-M2;
      durable columns land in P3-M3), so a same-command `CreateGame` retry
      replays a **semantically identical** `GameCreated` ack — original
      `game_id` + original token value, no re-issuance (Stage 2.8: the
      rev. 7 "byte-for-byte" wording is replaced by the semantic replay
      contract — multiplayer.md §8.8); concurrent identical
      creates serialize on the key and the loser replays the stored ack.
      The
      persistence-facing layer stores and compares **SHA-256 token hashes
      only** — digest over the raw 32 decoded bytes under the
     domain-separation prefix `"chess.invitation-token.v1"` (§9.6,
     Stage 2.6; no slow password hash — uniformly random 256-bit entropy,
     nothing to brute-force) — the hash-only **storage-boundary shape** is
     defined and enforced now
     (including the in-memory dev/test store); **durable** hash-only
     persistence lands in P3-M3. **Protocol-version negotiation logic**
     (multiplayer.md §4.5 rules 6–7; Stage 2.5 §14A D-4 — **updated
     in place by Stage 2.6**: pin major 1 / minor 0, per-frame check after
     upgrade authentication and before any command processing; undecodable
     first frame ⇒ close with no `Error`; absent version ⇒ major 0;
     `PROTOCOL_VERSION_UNSUPPORTED` + close on major mismatch; minor
     mismatch accepted with an informational log).
      **Command-surface and event-set completeness** (multiplayer.md §14A
      D-1/D-2, **owner-approved 2026-12-15**; D-2 **updated in place by
      Stage 2.6**): the `CancelGame` command and the `CommandAccepted` /
      lifecycle `GameEvent` variants land here, together with the Stage 2.6
      ack-contract fields — every ack carries `command_id` + post-transition
      `version`; `GameCreated`/`DrawClaimResult` gain both fields and
      `MoveApplied`'s payload `version` is reserved; the outer `GameEvent`
      envelope carries `game_id` + `version`, payloads carry actor/transition
      fields only (additive 1.0 → 1.1 minor bump).
- **Dependencies:** P3-M1; **ADR-0009 rev. 2 approved 2026-12-15** (commit
  ref `0a3ddab`; this milestone's gate is now closed) and §14A D-1/D-2/D-4/D-5
  **approved 2026-12-15** (same commit ref; D-3 **approved 2026-12-15**,
  round 45). ADR-0003
  rev. 3 / ADR-0006 rev. 4 were **Approved 2026-12-14** (carried from P3-M1).
  The real auth provider is **not** required at this milestone (§9.5,
  owner-approved decision #1). No Redis or other persistence mechanism is
  introduced at this milestone.
- **Acceptance:** unit matrix green (§12 rows 2, 4, 5): command-pipeline
  rejection matrix (membership/lifecycle/turn/version/idempotency), every
  invalid draw-offer transition, claim granted/inadmissible + automatic
  draws, expected-version validation + monotonic version progression
  (§6.1) under the per-game keyed mutex — **no SQL CAS testing at this
  milestone; the SQL compare-and-swap is required and tested in P3-M3**
  (§8.7) — error mapping (§10), lifecycle
  transitions incl. both resignation and checkmate paths; **concurrent
  identical-retry scenario** (§12 Concurrency row) exercised against the
   in-memory serialization: two identical commands for one game — the first
   commits, the second replays the stored result (§8.2 step 5, §8.7);
   **ack-contract tests** (Stage 2.6, multiplayer.md §4.4): every accepted
   mutating command acks exactly once with `command_id` + post-transition
   `version`; `ClaimDraw` inadmissible ⇒ `DrawClaimResult { granted =
   false, reason }` (a processed command, **not** an `Error`); rejection ⇒
    `Error` (§10), never an ack; same-payload replay returns the **stored
    ack** (semantically identical — same `command_id`, `version`, payload
    values; multiplayer.md §8.8, Stage 2.8);
    **CreateGame idempotency tests** (Stage 2.7, multiplayer.md §8.8):
    same-`command_id` + same-payload retry replays a **semantically
    identical** `GameCreated` ack (original `game_id` + original token
    value, no second issuance); different payload ⇒ `DUPLICATE_COMMAND`; two concurrent
    identical creates ⇒ exactly one game and one token, the loser replays
    the stored ack (in-memory `create_requests` map at this milestone);
    **draw-decline test** (Stage 2.7, multiplayer.md §5.5 rule 9): decline
    clears `pending_draw_offer`, increments the version by exactly 1,
    publishes `DrawOfferResponded { accepted: false }`, the post-decline
    snapshot reports no pending offer, and a same-`command_id` retry
    replays the stored ack;
    **terminal-move delivery tests** (Stage 2.7, multiplayer.md §4.4): a
    game-ending move (checkmate and at least one automatic-draw path)
    publishes `MoveApplied` followed by an authoritative `Snapshot` at the
    **same** version carrying the authoritative `result`; no extra version
    increment; non-terminal moves publish no snapshot; the client never
    finalizes a result from local inference;
    **event-envelope tests** (Stage 2.6, multiplayer.md §4.2/§6.4): every
   `GameEvent` carries `game_id` + `version` in the outer envelope;
   fan-out assembles the envelope once per logical subscription without
   per-connection payload duplication;
   **invitation-token test matrix** (§9.6, Stage 2.5 §14A D-5, updated
   in place by Stage 2.6): unknown/
    invalid token, lifecycle-expired token (game left `WaitingForPlayers`;
    no independent TTL), replayed token (second use), wrong-game token,
    wrong-seat token (**bearer** semantics: an unseated non-recipient
    presenter takes the free seat; an already-seated presenter hits the
    ordinary seat rules and the token survives),
    **failed-assignment non-consumption** (a join failing validation or seat
    assignment leaves the token valid), and **concurrent-consumption**
    (two joins presenting the same token — exactly one succeeds, the other
    is rejected `NOT_AUTHORIZED` / `invalid_invitation`); the raw token
    never appears in logs, errors, or snapshots; **protocol-version check**
    (undecodable first frame ⇒ close with no `Error`; absent version ⇒
    major 0; first-frame major mismatch ⇒ `PROTOCOL_VERSION_UNSUPPORTED` +
    close; minor mismatch tolerated; pre-`ConnectionReady` frame processed
    normally; §4.5 rules 6–7); **no production-readiness promise** —
   the in-memory dev/test infrastructure is the acceptance target
   (durable hash persistence → P3-M3; real auth provider → P5).
- **Exclusions:** no persistence (in-memory only — no PostgreSQL locking,
  transactions, or durability guarantees, §8.7; the hash-only storage
  *boundary shape* is defined now, the durable hash-only store lands in
  P3-M3), no transport, no clocks or penalty ledger (dropped with clocks,
  §13), no Redis, no production auth provider (§9.5).

### P3-M3 — Persistence (PostgreSQL + file adapter)

> **Gate (Stage 3.0, updated Round 45):** P3-M3 is **not authorized** by the
> design stage, and this documentation update does **not** authorize
> implementation either. The design-stage approvals — ADR-0005 **rev. 3** and
> §14A decisions **D-6…D-10** (each blocks P3-M3 per its entry; D-3's
> `GameRecord` placement is also load-bearing) — were **owner-approved
> 2026-12-15** (round 45); the approval deliverable (M3.0) is complete, but
> starting P3-M3 code still requires **separate owner authorization**.
> SQL-driver/tooling, async-trait, AES-GCM crate, and CI PostgreSQL
> provisioning are **implementation choices** for these milestones (AGENTS.
> md dependency-evaluation rule), not owner decisions.
>
> **Gate (Round 49, updated 2026-12-16 — *historical; superseded by Round 52*):**
> At the time of this gate, P3-M3.1 landed (commit `8341afd`, 2026-12-16) but
> was **not accepted** — the independent review found the delivered contract
> diverges from the persistence design in two places: (a) the caller supplies
> the invitation token and `create_game` returns a bare `GameRecord`
> (ADR-0005 rev. 4 §11 now requires the repository to generate the `GameId`
> and token and to return a recoverable `CreatedGame` result); (b)
> `GameRecord` carries no pending draw-offer field (ADR-0005 rev. 4 §12 /
> multiplayer.md rev. 10 require durable pending-offer state with restart
> reconstruction). Both divergences were resolved by the **owner-approved**
> ADR-0005 rev. 4 / multiplayer.md rev. 10 amendments; the correction was
> scoped to the new gated stage **P3-M3.1b — Contract Conformance
> Corrections** below. **M3.1b was not authorized by Round 49** — it required
> explicit owner authorization after Round 49 review, and **M3.2 remained
> unauthorized**, gated on M3.1b review. *Current status (Round 52): P3-M3.1
> and P3-M3.1b are both accepted; M3.2 and subsequent milestones remain
> unauthorized.* The overall multiplayer architecture and this roadmap remain
> **Proposed**.
>
> **Gate (Round 52, updated 2026-12-16):** The owner has accepted **P3-M3.1**
> (delivered in commit `8341afd`) and **P3-M3.1b** (delivered in commit
> `9ec0761d332beaa09774e215697849dbc30e0d3e`, parent `aab3c62`, 2026-12-16)
> following independent review. The two divergences identified in the Round 49
> review of the original M3.1 delivery have been resolved by the M3.1b
> corrections: `create_game` now returns `CreatedGame { record,
> invitation_token }` with repository-generated identity, and `GameRecord`
> carries the pending-draw-offer field. **P3-M3.2 remains NOT AUTHORIZED** —
> PostgreSQL adapter implementation and all subsequent milestones require
> separate owner authorization. The overall multiplayer architecture and
> this roadmap remain **Proposed**.
>
> **Gate (Round 55, updated 2026-12-19):** The owner approved five decisions
> for the P3-M3.2 persistence/outbox contract: **OD-1 — Option A, the
> transactional outbox** (the notification intent is committed atomically in
> the owning transition's PostgreSQL transaction) and **AM-1…AM-4**
> (`multiplayer.md` §14B): strict terminal-event-before-authoritative-snapshot
> ordering; monotonic snapshot versions with stale snapshots rejected (an
> approved **amendment**, not a pre-existing rule); withdrawal of the special
> version-zero broadcast delivery proposal; and per-physical-connection
> registration/initialization/watermarks. Recorded in **ADR-0005 rev. 5** (§13,
> §1/§2/§10 amendments) and **multiplayer.md rev. 11** (§6.2/§6.4/§7.2/§7.3/
> §7.3d/§7.4/§8.2/§8.8, §14A **D-12**, §14B). The finalized implementation
> plan is `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (M1–M9 stages).
> **This gate authorizes documentation and plan finalization only — P3-M3.2
> implementation remains NOT AUTHORIZED** pending the owner's review and
> approval of the finalized contract and plan. P3-M4 and later boundaries are
> unchanged. The overall multiplayer architecture and this roadmap remain
> **Proposed**.
>
> **Gate (Round 56, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> Five **contract-detail corrections** were made to the Round 55 outbox design
> before implementation starts. **No owner decision changed** — OD-1 and
> AM-1…AM-4 are preserved verbatim (AM-1's application is *strengthened*). The
> corrections, recorded in ADR-0005 rev. 5 §13, `multiplayer.md` rev. 11
> §6.4/§6.5/§7.3d/§7.4/§14A D-12, and
> `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
> - **R56-1 — completion barrier corrected.** "Mark dispatched when ≥1
>   per-connection completion is terminal" was too weak: with ≥2 eligible
>   connections, one `Written` and one `Failed` could mark the row dispatched
>   while an eligible connection never received the notification. The rule is
>   now: mark iff the eligible set is empty, **or** every eligible connection
>   is terminal (`Written`/`Disconnected`) **and none is `Failed`** — a **single**
>   condition `N = ∅` under the lattice `Pending < Failed < Disconnected <
>   Written` (**R63-2**; the two clauses are the same test, and `Failed` being
>   non-terminal means `N = ∅` already excludes it). The barrier **waits while any
>   aggregate is non-terminal (`Pending` or `Failed`, R63-1)** — a `Failed`
>   recipient does **not** end the wait. `Failed`
>   is non-terminal, retryable while the connection stays registered, and
>   **blocks** the mark; there is no partial-success mark. Recovery is **retry**
>   — the Round 55 claim that "`Failed`-only with no written peers is
>   recoverable by client gap detection" is **withdrawn**.
> - **R56-2 — fencing repaired.** The Round 55 claim that a stale worker
>   "enqueues nothing stale because the registry write happens after the mark
>   would have succeeded" is **withdrawn** — the registry write and enqueue
>   precede the mark. The claim `UPDATE` now returns `claim_token`, validated
>   by **read-back before any registry mutation or enqueue**; the enqueue is
>   fenced by that validation plus the process-local lock, not by the mark. A
>   stale worker's failed mark records no completion, and the earlier enqueue
>   is an idempotent duplicate (AM-2).
> - **R56-3 — delivered watermark.** `W_c` is the connection's **delivered**
>   watermark (highest version `v` with a terminal completion for **every** row
>   of version ≤ `v`), so a connection `Written` for a terminal version's event
>   row stays eligible for that version's **snapshot** row — otherwise it would
>   apply the terminal event but never receive the snapshot carrying `result`.
>   The eligible set is recomputed under the lock at dispatch and is a **fixed
>   set captured at that critical section**.
> - **R56-4 — per-connection delivery contract.** Normative: FIFO, one message
>   at a time, exactly-once handle resolution, a write failure resolves
>   `Failed` and **halts that connection's queue** until the earlier message
>   resolves, close/termination resolves every pending handle `Disconnected`.
>   Ordering is now stated at **both** the outbox-row level and the per-
>   connection level, with the invariant: *no later snapshot may be written on
>   a connection while an earlier terminal event for that connection is
>   unresolved*. **M3.2's test doubles must support a "stuck" mode**, and the
>   explicit liveness trade-off (a persistently `Failed` connection blocks that
>   game's whole outbox head, bounded by P3-M4 timeouts) is recorded.
> - **R56-5 — the outbox is not an event log.** It stores **delivery** and
>   recovery payloads, is keyed by delivery state rather than an append-only
>   event sequence, holds at most one event and one snapshot row per version,
>   and has **no replay-from-outbox recovery path**. Canonical history remains
>   `games` + `game_moves` + `initial_fen`. §6.5's reference to "§8.2 step 12"
>   is corrected: the intent is inserted **inside** the transition transaction
>   (step 11), with in-memory state advancing at step 13.
>
> **M3.2 scope additions from these corrections:** the claim `UPDATE` gains
> `RETURNING id, claim_token, claim_expires_at`; a **claim-token validation
> read-back** step precedes every registry mutation and enqueue; the completion
> aggregation implements the all-eligible-terminal barrier with `Failed`
> blocking; the delivered-watermark definition; the FIFO one-at-a-time writer
> contract with failure halting the queue; and test doubles covering the
> "stuck" mode plus the six-case per-connection ordering matrix. The **M3.2 ↔
> P3-M4 boundary is unchanged and made explicit**: M3.2 owns the durable
> intent, claim/reclaim with fencing and lease, per-connection channels,
> recipient recomputation, completion aggregation, the `NotificationSink`
> trait with the `Completion` enum and test doubles, per-connection
> initialization and watermarks, and the persistence/concurrency/real-PG
> tests; **P3-M4** owns real socket writes and completion callbacks, the
> WebSocket writer task, send timeout, half-open detection, connection
> lifecycle, and transport-level ordering enforcement. An M3.2 `Written`
> outcome is a **test-double outcome** modelling socket-write completion, so
> the barrier is fully validated with no transport.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 56 (§52).

> **Gate (Round 57, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> Two **contract-detail corrections** were made to the Round 56 channel-drain
> and retry design before implementation starts. **No owner decision changed**
> — OD-1 and AM-1…AM-4 are preserved verbatim (AM-2's application is
> *strengthened*: duplicate-tolerant retry is the sole recovery path). The
> corrections, recorded in ADR-0005 rev. 5 §13, `multiplayer.md` rev. 11
> §6.4/§7.4, and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`
> (§3.2/§3.3/§3.4/§7.3/§8.3/new §8.3a/§9.2/§14):
> - **R57-1 — channel drain interface and writer contract made exact.** The
>   Round 56 `take_all` wording is replaced by a three-operation interface —
>   `push` (append under `L_game`), `take_one` (the writer takes exactly one
>   message, no lock held), and `resolve_all(completion)` (resolve every
>   queued handle exactly once) — and the nine-item per-connection writer
>   contract is made explicit: obtain-one, in-flight isolation, success ⇒
>   `Written` and continue, failure ⇒ resolve `Failed` and **halt that
>   connection's drain** (resume only on a retry install or close), successors
>   stay queued and unresolved, the retry lands ahead of any successors
>   (provably the sole entry under head-only claim, so no `push_front` is
>   added), disconnect resolves in-flight + queued exactly once `Disconnected`
>   (queued via `resolve_all`, the in-flight handle via the writer path or its
>   `Sender` drop), and cancellation/termination resolves in-flight + queued
>   exactly once. This supersedes the loose "halts until the earlier message
>   resolves" wording in `multiplayer.md` §6.4/§7.4 and ADR-0005 §13.
> - **R57-2 — eligibility is the delivered watermark alone.** The Round 56
>   "exclude a connection with a recorded terminal completion for the row
>   being dispatched" rule is **withdrawn**. Eligibility is
>   `E = { c : c registered AND W_c < V }` **alone**; a connection `Written`
>   for a terminal version's event row still has `W_c = V - 1 < V` and remains
>   in the retry set for **both** the event row (a duplicate deduplicated per
>   AM-2) and the snapshot row. Duplicate-tolerant retry is the sole recovery
>   path. The per-connection ordering invariant is enforced by head-only claim,
>   the corrected barrier, and the writer halt — **not** by exclusion. Concrete
>   per-connection operation sequences are added to the plan (§8.3a) and the
>   test matrix is extended (plan §14). `multiplayer.md` carried **no**
>   exclusion claim, so only the writer-drain wording in §6.4/§7.4 needed
>   tightening.
>
> **M3.2 scope additions from these corrections:** the `NotificationSink`
> channel interface is pinned to exactly `push`/`take_one`/`resolve_all` (no
> `push_front`, no `take_all`); the retry enqueue targets the **whole**
> recomputed eligible set (no per-row exclusion); and the test matrix gains
> the watermark/duplicate-delivery and barrier-agreement tests plus the
> §8.3a per-connection sequence tests. The **M3.2 ↔ P3-M4 boundary is
> unchanged**: M3.2 owns the transport-neutral channel abstraction, retry
> eligibility, completion aggregation, and the test doubles; **P3-M4** owns
> socket writes, completion callbacks, and transport-level ordering
> enforcement.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 57 (§53).

> **Gate (Round 58, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> Three **contract-detail corrections** were made to the Round 56/57 retry and
> completion design before implementation starts. **No owner decision changed**
> — OD-1 and AM-1…AM-4 are preserved verbatim (AM-1 and AM-4 applications are
> *clarified*, not changed). The corrections, recorded in ADR-0005 rev. 5 §13,
> `multiplayer.md` rev. 11 §6.4/§7.4, and `docs/architecture/plans/
> p3-m3.2-postgres-outbox.md` (§2.6/§3.3/§3.4/§7.2/§8.1/§8.3/§8.3a/§9.2/§14):
> - **R58-1 — retry ordering made implementable.** The "retry lands ahead of any
>   successors" claim is **retracted**: ordinary FIFO `push` appends and never
>   overtakes a queued successor. The invariant is made explicit and normative:
>   **at most one outstanding outbox message per (physical connection, game
>   subscription) channel**, enforced by head-only outbox claim, the completion
>   barrier, and one message per `(row, connection)` per dispatch attempt — so a
>   retry is the **sole** entry while its row's earlier message is unresolved or
>   a successor is queued. The only two-message state is the concurrent-worker
>   reclaim overlap (worker A enqueues, lease expires before completion, worker
>   B reclaims and enqueues the duplicate), fenced by claim-token read-back and
>   mark fencing, deduplicated per AM-2, FIFO-safe. The AM-4 init snapshot is
>   the channel's **first frame**, preceding every outbox row message. No
>   `push_front` or fourth channel operation is added; the artificial-successor
>   retry test sequence is rewritten to the actual permitted state, and the
>   failure, retry, duplicate-delivery, and writer-halt tests are retained.
> - **R58-2 — disconnection and writer termination distinguished.** A dropped
>   `oneshot::Sender` proves only that the channel/writer is gone — cancellation
>   or panic can also drop it. **Actual physical disconnect** is the connection
>   lifecycle removing the connection under `L_game` and resolving every queued
>   and in-flight completion handle exactly once `Disconnected` — the **only**
>   terminal-success case. An **unexpected writer cancellation or panic while
>   still registered** resolves the in-flight handle `Failed` (non-terminal,
>   blocks the mark) and leaves queued handles unresolved until the lifecycle
>   (owner of the writer's join handle) restarts the writer (queued retained;
>   drain resumes) or removes the connection (all handles resolve
>   `Disconnected`). The all-eligible-terminal barrier is unchanged.
> - **R58-3 — writer wake-up defined race-free.** `ConnectionChannel` carries
>   internal `closed: bool` and `wakeup: Notify` state (guarded by the queue
>   mutex; **not** a fourth public operation — the interface remains
>   `push` / `take_one` / `resolve_all`): `push` enqueues under the mutex then
>   notifies; the writer takes one message when present and otherwise blocks on
>   the notification and re-checks; the close path sets `closed` under the mutex
>   then notifies; the writer drains until the queue is empty before waiting, so
>   one stored permit suffices and there is no lost-wakeup race.
>
> **M3.2 scope additions from these corrections:** the channel type carries
> internal `closed`/`wakeup` state without a fourth public operation; the
> implementation must classify writer termination as `Failed`-until-lifecycle
> rather than `Disconnected`; and the test matrix gains the concurrent-worker
> reclaim-overlap test, the unexpected-writer-termination tests, and the
> wake-up/halt-resume tests. The **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2
> owns the transport-neutral channel abstraction, retry eligibility, completion
> aggregation, and the test doubles; **P3-M4** owns socket writes, completion
> callbacks, and transport-level ordering enforcement.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 58 (§54).

> **Gate (Round 59, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> One **contract-detail correction** was made to the Round 56/57/58 failure
> design before implementation starts: under the concurrent-worker reclaim
> overlap, worker A's in-flight message can fail while reclaiming worker B's
> same-row duplicate is already queued, so the Round 58 unconditional writer
> halt stranded that duplicate and the "queue is provably empty at retry time"
> claim was false in that interleaving. **No owner decision changed** — OD-1
> and AM-1…AM-4 are preserved verbatim (AM-1's application is *clarified*: the
> drain continuation preserves strict terminal-event-before-snapshot ordering
> under the reclaim overlap). The corrections, recorded in ADR-0005 rev. 5 §13,
> `multiplayer.md` rev. 11 §6.4/§7.4, and `docs/architecture/plans/
> p3-m3.2-postgres-outbox.md` (header/§2.7/§3.3/§3.4/§7.2/§8.3/§8.3a/§9.2/§14):
> - **R59-1 — invariant wording made exact.** "At most one outstanding outbox
>   message" now distinguishes **queued** messages from the writer's
>   **in-flight** message. Normal-operation bound: at most one outstanding
>   message per `(physical connection, game subscription)` channel.
>   Concurrent-reclaim bound: the same channel may additionally hold a bounded
>   number of **same-row** duplicates. The bound is **per channel** — not per
>   row, not per game. The AM-4 init snapshot remains the channel's first
>   frame; FIFO and AM-1 ordering are preserved.
> - **R59-2 — writer drain continuation after `Failed` (replaces the Round 58
>   unconditional halt).** After resolving `Failed`, the writer takes the next
>   message once via `take_one()` and compares its **outbox row identity**
>   (`game_id`, `version`, `kind` — already carried on `OutboxMessage`; the
>   failed identity is writer-local; no interface change, no fourth public
>   operation): queue empty ⇒ effective halt (blocks on the wake-up notify,
>   connection stays registered, next attempt lease-driven); same row identity
>   ⇒ permitted same-row reclaim duplicate ⇒ write and continue; different row
>   identity ⇒ legitimate successor of an already-dispatched row ⇒ write and
>   continue (reachable only when the failed row's pair aggregate reached
>   `Written` via another attempt, since `Failed` is non-terminal and blocks
>   the barrier); an impermissible successor cannot occur under head-only claim
>   — a defensive assertion whose violation pushes the message back via
>   `push()` (append, never reorder) and halts. **No busy loop:** each
>   `take_one()` removes one message and the failed message is never retried
>   by the writer (its next attempt is lease-driven).
> - **R59-3 — per-`(row, connection)` outcome aggregation at the barrier.**
>   **Any attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒
>   `Disconnected`; else `Failed`; else `Pending`.** A stale worker's `Failed`
>   never overrides a peer's `Written`; a stale worker's mark attempt returns 0
>   rows (token fencing); the writer records each resolution under the
>   message's row identity so the barrier reads the aggregate; deduplication
>   remains per AM-2.
>
> **M3.2 scope additions from these corrections:** the writer's failure path
> implements the row-identity drain-continuation rule with the defensive
> assertion and the no-busy-loop termination; the completion barrier aggregates
> outcomes per `(row, connection)` rather than per single attempt; and the test
> matrix gains the reclaim-overlap-with-failed-in-flight test (plan §8.3a
> sequence 8, §14), the pair-aggregation test, and the updated writer-failure
> and ordering tests. The **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2 owns
> the transport-neutral channel abstraction, retry eligibility, completion
> aggregation, and the test doubles; **P3-M4** owns socket writes, completion
> callbacks, and transport-level ordering enforcement.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 59 (§55).

> **Gate (Round 60, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> Two **contract-detail gaps** in the Round 59 design are closed before
> implementation starts: the aggregation rule R59-3 said *what* the barrier must
> read but not *how* independent completion receivers share per-`(row,
> connection)` outcomes (the independent `oneshot::Sender<Completion>` handles
> carry no shared history, so a stale worker could observe only its own
> `Failed`), and the Round 59 reclaim-overlap bound asserted a *bounded* number
> of same-row duplicates, which the architecture does not enforce. **No owner
> decision changed** — OD-1 and AM-1…AM-4 are preserved verbatim, and R13
> single-instance / process-local is unchanged. The corrections, recorded in
> ADR-0005 rev. 5 §13, `multiplayer.md` rev. 11 §6.4/§7.4, and
> `docs/architecture/plans/p3-m3.2-postgres-outbox.md`
> (§2.8/§3.1/§3.3/§3.4/§6.2/§7.2/§8.3/§8.3a/§9.2/§14):
> - **R60-1 — the aggregation rule gains a concrete shared mechanism.** A
>   **process-local `PairCompletionRegistry` owned by the game's outbox
>   dispatcher** (**M3.2 scope**), keyed by the outbox row's `UNIQUE
>   (game_id, version, kind)` triple **plus** the physical connection identity,
>   holding a `PairOutcome` lattice `Pending < Failed < Disconnected < Written`
>   plus a `changed: Notify`. Seven normative rules: **(1) registration** — a
>   `Pending` entry for every `c ∈ E` inside the claim step's `L_game` critical
>   section, **before** any `push`, as a **monotone merge that is a no-op over
>   an existing entry** (a retry never erases a prior outcome); **(2)
>   reporting** — every resolving party (writer success, write failure, drain
>   continuation, `resolve_all`, and the R58-2 cancellation-while-registered
>   drop, recorded by the **connection lifecycle** that owns the writer join
>   handle) calls `record(key, outcome)` under the registry mutex immediately
>   after resolving, then notifies; **(3) merge** — the maximum over the
>   lattice, **monotone and commutative**, so recording order is irrelevant and
>   a stale `Failed` never lowers a peer's `Written`; **(4) barrier read** — a
>   short mutex read per captured `c ∈ E` with **no other lock held**, waiting on
>   `changed` while **any aggregate is non-terminal (`Pending` or `Failed`,
>   R63-1 — the wait condition is `N ≠ ∅`)** (bounded by IC-9, which now governs
>   **both** waiting states); an **absent
>   entry is terminal** (unregistered ⇒ `Disconnected` per R58-2; registered ⇒
>   a peer already marked, cleanup (a) ran); *absent + registered + undispatched*
>   **never arises** — asserted in tests; record **and** cleanup notify;
>   **(5) attempt association** — the key is **attempt-agnostic**, per-attempt
>   attribution stays in the durable `attempts` field and the claim-token
>   history, and **no fencing is added on the record path** (the durable fence
>   remains the claim token validated at the mark); **(6) cleanup** — (a) the
>   marking worker removes that row's entries for **all** connections under
>   `L_game` and notifies, (b) the disconnect critical section removes the
>   disconnecting connection's entries under `L_game` (a reconnect is a new
>   physical identity per AM-4), (c) lease expiry changes nothing, (d)
>   cancellation records `Failed` and the entry persists until resolution or
>   cleanup, (e) a restart leaves the registry **empty** with rows undispatched
>   and reclaimable — **no durable state required**; a record racing a cleanup
>   may re-insert a terminal entry that is never read and is removed when its row
>   is marked; **(7) lock order** `L_game` → registry mutex → channel mutex,
>   the registry mutex released **before** any `push` and a **leaf** on the
>   record path — acyclic, with **no lock held across any await or notify**.
>   **No new `OutboxMessage` field, no schema change, and no fourth public
>   channel operation**: `ConnectionChannel` remains exactly
>   `push` / `take_one` / `resolve_all`. **Option B (durable /
>   database-coordinated pair state) evaluated and rejected** — it would add a
>   schema change (against OD-1), a transaction-ownership question (the writer
>   resolves outside any DB transaction), retry/replay logic, cleanup, and write
>   amplification, with **no correctness gain**: under R13 single-instance the
>   only consumer of the aggregate is the in-process barrier, and the durable
>   source of truth is already the outbox row plus the claim token. A multi-
>   instance migration (a P4 limitation) would replace the registry behind the
>   **same barrier rule**; the barrier interface does not change.
> - **R60-2 — the reclaim-overlap bound corrected.** The "bounded number of
>   same-row duplicates" claim is **corrected**: the architecture enforces **no
>   finite maximum**. The count equals the number of dispatch attempts made while
>   prior attempts are outstanding, and the worst case is **unbounded** — a stuck
>   writer lets every lease expiry install another same-row duplicate.
>   **Correctness is bound-independent**: every duplicate is FIFO-appended
>   (`push`, append — never reordered), resolved **exactly once**, and merged by
>   a monotone, order-independent merge, so any count — including unbounded —
>   yields the same aggregate, the same barrier outcome, and the same AM-1
>   ordering, with exactly **one** registry entry per `(row, connection)`
>   regardless of attempt count. Bounding is **operational only**: lease length
>   and worker count (IC-6), the barrier wait bound (IC-9), `attempts` alerting
>   (IC-10), and — in P3-M4 — `send_timeout` and half-open detection closing a
>   stuck connection.
>
> **M3.2 scope additions from these corrections:** M3.2 owns the process-local
> `PairCompletionRegistry` and its seven rules — registration under the claim
> critical section, per-party `record` calls, monotone merge, the no-lock barrier
> read, the five cleanup cases, and the `L_game` → registry → channel lock order
> — plus the test matrix additions listed in plan §14 (registration precedes
> `push`; monotone no-op merge; record-then-notify; barrier read with no lock
> held; absent-entry terminality for both causes; the never-arises invariant;
> cleanup notifications; lock-order/leaf assertions; restart with an empty
> registry; the plan §8.3 Case A and Case B interleavings; simultaneous
> reporting; repeated reclaims with ≥2/≥3/≥8 duplicates; disconnect with
> multiple attempts; writer-cancellation recording; cleanup on mark;
> restart/recovery; no stale overwrite; no snapshot overtaking). The
> **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2 owns the transport-neutral
> channel abstraction, retry eligibility, completion aggregation (now including
> the registry), and the test doubles; **P3-M4** owns socket writes, completion
> callbacks, transport-level ordering enforcement, `send_timeout`, and
> half-open detection.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 60 (§56).
>
> **Gate (Round 61, updated 2026-12-19 — *within rev. 11; no revision bump*):**
> Two **races inside the Round 60 contract detail** are closed before
> implementation starts: the Round 60 barrier wake-up protocol assumed that
> notifying after every mutation is sufficient to wake a waiting barrier, and
> the Round 60 cleanup rule 6(e) assumed a record racing a cleanup could
> re-insert a terminal entry that a later cleanup would remove. Both are false.
> **No owner decision changed** — OD-1 and AM-1…AM-4 are preserved verbatim,
> and R13 single-instance / process-local is unchanged. The corrections,
> recorded in ADR-0005 rev. 5 §13, `multiplayer.md` rev. 11 §6.4/§7.3d/§7.4,
> and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`
> (§2.9/§3.1/§3.3/§3.4/§6.2/§7.2/§8.3/§8.3a/§9.2/§14/§16):
> - **R61-1 — the barrier wake-up protocol corrected (R62-1/R62-2 verified
>   against Tokio 1.54.2).** The Round 60 claim that
>   "record **and** cleanup notify, so no terminal transition is missed" is
>   **necessary but not sufficient**. Exact `tokio::sync::Notify` semantics,
>   **verified against Tokio 1.54.2** (`Cargo.lock`; the IC-5 verification step is
>   discharged): `notify_waiters()` wakes **only waiters already created** at the
>   call instant and performs **no wake-up and stores no permit** when none are;
>   `notify_one()` wakes at most one waiter and otherwise stores
>   **exactly one** permit (surplus calls while a permit is stored are no-ops);
>   `changed.notified()` **creates** the `Notified` future and Tokio guarantees it
>   receives every `notify_waiters()` call made **after creation**, even before it
>   is polled or enabled; `Notified::enable()` requires a `Pin<&mut Notified>`,
>   registers the future for **`notify_one()` only**, and is **not required** for
>   `notify_waiters()`; a completed future is **fused** and cannot be reused; and
>   there is **no `Notified::disable()`** — unregistration happens on **drop**.
>   (The Round 61 wording "a `Notified` future is **not registered** until polled
>   or `Notified::enable()` is called, and `disable()` unregisters it" is
>   **withdrawn**.) A `record` or cleanup issued **between** a barrier's
>   aggregate read and its **would-be wait** is therefore **lost**, and the barrier
>   blocks until IC-9 expires. The barrier now uses a **create-before-read**
>   protocol: **create** and `tokio::pin!` a **fresh** `Notified` **before** the
>   aggregate read, `enable()` it only when the strategy also uses `notify_one()`
>   (optional for `notify_waiters()`), `await` it only while the aggregate is still
>   `Pending`, and **re-read after every wake-up** — the notify is an **edge hint**
>   and the aggregate is the **authoritative state**, so a spurious wake is
>   harmless. A notify issued **after the future is created and before the read**
>   is received, and the read already observes the terminal state, so the
>   iteration breaks without awaiting. `notify_waiters()`
>   is **required**; `notify_one()` is **rejected** — one stored permit cannot
>   serve N barrier waiters (workers A and B both in the barrier under the
>   reclaim overlap); the R58-3 single-permit channel argument **does not
>   transfer** because that notify has exactly one consumer per channel while
>   `changed` has N barrier waiters. No lock is held across the create, the
>   read, or the `await`. Every mutating path notifies — `record` with the key
>   present, cleanup (a) on mark, cleanup (b) on disconnect, and the R58-2
>   cancellation classification — **except a dropped record** (R61-2). Cancellation
>   is safe: dropping the `Notified` unregisters the waiter (there is no
>   `disable()`), and a notify issued with no created waiter is **not lost
>   information**, because the barrier re-reads on entry and after every wake.
>   **Rejected alternatives
>   recorded:** `notify_waiters()` alone (Round 60), `notify_one()` alone, a
>   `watch`-based generation counter (equivalent but adds a second reactive field,
>   a per-read comparison, and a new invariant — **not adopted**), and tombstones.
> - **R61-2 — entry retirement corrected.** The Round 60 rule 6(e) allowance that
>   a record racing a cleanup "may re-insert a terminal entry … removed by
>   cleanup (a) when its row is marked — bounded" is **false for a marked row**: a
>   row is marked **exactly once** (`dispatched_at` is set and the mark predicate
>   requires `dispatched_at IS NULL`), so cleanup (a) never runs again and a
>   re-inserted entry would be a **permanent orphan**; for an unregistered
>   connection the entry is never read but would still persist. `record` is
>   corrected to **merge-if-present, drop-if-absent** (absent ⇒ dropped, no entry,
>   no notify), and **registration is the sole creator of entries** (only the
>   claim step's `L_game` critical section, before any `push`). Absence means the
>   pair was already retired by cleanup (a) (row marked) or cleanup (b)
>   (connection unregistered), both of which already notified, so dropping loses
>   **no wake-up and no information**. **No tombstones, no new field, no new
>   lock, no lock-order change** — `record` stays a registry-mutex **leaf** and
>   retirement keeps `L_game` → registry mutex. Each key is **created at most once
>   and removed at most once** per process lifetime (a marked row is never
>   re-registered; a different row is a different `version`/`kind` key; a
>   reconnect is a **new physical identity** per AM-4, hence a new
>   `ConnectionId`), which **proves** the registry is bounded by the number of
>   **live** `(row, connection)` pairs — upgrading the Round 60 "bounded" claim
>   from an assertion to a consequence of the lifecycle. Rule 4's "absent ⇒
>   terminal" and the invariant "*absent + registered + undispatched* never
>   arises" remain sound.
> - **R61-3 — twelve required interleaving tests** (plan §14, **normative**),
>   each stating the expected **registry state**, **barrier result**, **mark
>   result**, and **cleanup result**: (1) notify between the aggregate read and
>   the would-be wait; (2) notify before waiter registration; (3) multiple
>   barrier waiters observing one terminal transition (distinguishing
>   `notify_waiters` from `notify_one`); (4) `Written` then stale `Failed` before
>   mark; (5) `Written` → mark → cleanup → delayed stale `Failed` (record
>   dropped, no orphan); (6) disconnect → cleanup → delayed writer/lifecycle
>   report; (7) record racing **row** retirement, both lock-acquisition orders;
>   (8) record racing **connection** retirement, both orders; (9) repeated late
>   reports (N = 3/8/20) never recreate entries, registry size == live pairs;
>   (10) a valid peer's `Written` visible until the mark decision; (11) no
>   snapshot overtakes an unresolved terminal event for duplicate counts 2/3/8,
>   no IC-9 timeout when all outcomes are known; (12) no handle or notification
>   silently lost (exactly one resolution per taken handle, every retirement
>   notifies, every wake re-reads, no `Notified` waiter left registered after
>   deciding).
>
> **No new IC.** R61-1 and R61-2 are normative contract details, not
> implementation choices, so no IC-1…IC-14 entry is added; IC-9 still bounds the
> barrier wait and its existing condition ("the barrier must not hold `L_game`
> across the wait") is preserved. **No new `OutboxMessage` field, no schema
> change, no new dependency, and no fourth public channel operation.**
>
> **M3.2 scope additions from these corrections:** M3.2 owns the barrier's
> create-before-read wait loop (R61-1, corrected by R62-1/R62-2 against Tokio
> 1.54.2 — a fresh `Notified` created and pinned before the read; no lock held
> across the create, the read, or the `await`),
> the merge-if-present / drop-if-absent `record` rule, and the sole-creator
> registration rule — plus the twelve R61-3 interleaving tests in plan §14,
> the two new sequences in plan §8.3a, and the ten R62-3 implementation-level
> barrier tests in plan §14. The **M3.2 ↔ P3-M4 boundary is
> unchanged**: M3.2 owns the transport-neutral channel abstraction, retry
> eligibility, completion aggregation and its registry, and the test doubles;
> **P3-M4** owns socket writes, completion callbacks, transport-level ordering
> enforcement, `send_timeout`, and half-open detection.
>
> **P3-M3.2 implementation remains NOT AUTHORIZED** after these corrections —
> the owner's review and approval of the corrected contract and plan is still
> required. P3-M4 and later boundaries are unchanged. The overall multiplayer
> architecture and this roadmap remain **Proposed**. Round history:
> review-notes.md round 61 (§57).

- **Scope:** `GameRepository` trait (§7.2 — **rev. 10 form per ADR-0005
  rev. 4 §11, §14A D-9**: `create_game` returns **`CreatedGame { record,
  invitation_token }`** — the repository generates the `GameId` and the
  token itself and the caller supplies neither — `load_game`,
  `load_active_games`, `commit_transition`; the
  repository owns the **complete state-dependent transaction** — all
  membership/lifecycle/legality/expected-version checks run inside the
  adapter against the locked row; **no** `record_command_result`;
  `list_open_games`/`GameSummary` **deferred to P4**); PostgreSQL adapter +
  schema migrations for the §7.3 schema (`games`, `game_players`,
  `game_moves`, `game_commands`, `create_requests`, and — **rev. 11 /
  ADR-0005 rev. 5 §13** — **`notification_outbox`**) with the §7.4
  constraints (unique seats, unique
  `(game_id, player_id, command_id)`, unique `(player_id, command_id)` for
  create requests — Stage 2.7, ply constraint) and the **rev. 10 columns**
  (§14A D-6/D-7/D-10): `game_commands.payload_hash`/`create_requests.
  payload_hash` as raw **`BYTEA NOT NULL CHECK (octet_length = 32)`**,
  `resulting_version BIGINT NOT NULL CHECK (>= 0)`, `ack_payload TEXT NOT
  NULL` (versioned-JSON durable ack — §7.3b; accepted no-ops record the
  unchanged version; **`GameCreated` never stored**; no stored ack payload
  may contain a token), **no** `outcome`/`error_code` columns (recorded
  rows are accepted/processed commands only — §7.3c, P3-M2 parity), and the
  **rev. 4 / ADR-0005 §12 pending-draw-offer columns** on `games`
  (`pending_draw_offer_player_id UUID NULL` +
  `pending_draw_offer_created_at_version BIGINT NULL`, pair `CHECK` +
  composite FK to `game_players (game_id, player_id)` — §7.3/§7.4);
  **rev. 11 (§7.3d, §14A D-12):** the notification intent is inserted as
  `notification_outbox` row(s) **inside the owning transaction** (one `event`
  row; **two** rows — `event` then `snapshot` — for a terminal transition, per
  **AM-1**), claimed **head-only** by
  `version ASC, (kind = 'snapshot')::int ASC, id ASC` under a `FOR UPDATE`
  lock with claim-token fencing, and dispatched only after a **terminal**
  (`Written`/`Disconnected`) completion from every eligible connection;
  `create_game` inserts one `version = 0`, `kind = 'event'` row (**AM-3**) and
  the invitation token reaches the creator only through the private
  `CommandAck::GameCreated`;
  `commit_transition`
  implementing the full §8.2 transaction sequence (idempotency lookup,
  row lock, post-lock idempotency re-lookup, membership/lifecycle/
  legality/expected-version checks, candidate transition, CAS + atomic
  multi-table insert incl. the command record with `ack_payload` +
   `resulting_version`, commit, then publish — **rev. 11:** no separate
   post-commit publish step for the notification intent; the outbox worker
   delivers the committed intent rows after commit, per §7.3d) at **READ
   COMMITTED**
  isolation, with the §8.4 deadlock/serialization retry (fresh
  transaction; original `command_id`/payload preserved) and
  unique-constraint recovery (rollback + fresh transaction with
  idempotency lookup); file adapter per §7.7
  (whole-document atomic replacement, per-game read-modify-write
  serialization under the keyed mutex — load, idempotency lookup,
  membership/lifecycle validation, expected-version validation, transition
  computation, atomic replacement, then in-memory update and publish only
  after replacement succeeds — single-process, dev/test only; corruption
  detection, quarantine) **plus the CreateGame idempotency index** at
  `<data>/create_requests/<player_id>/<command_id>.json` (§14A D-8:
  ordered writes — game document then index entry; ack only after both
  writes; orphan game documents quarantined on restart, never repaired;
  index entries never deleted; UUID path-component validation; same §8.8
  envelope/AAD/key rules, no plaintext); deterministic
   reconstruction (§7.5) + restart recovery (repository `load_active_games`
   → §7.5 reconstruction; with a durable store the in-memory registry
   becomes a post-commit projection/cache, §7.2);
   **invitation-token persistence** (owner-approved decision #5, §9.6):
    token **hash only** for verification — the raw token is never stored
    in plaintext or logged. P3-M2
    defined and enforced the **hash-only storage-boundary shape** on the
    in-memory store (Stage 2.5 — multiplayer.md §14A D-5, §9.6); P3-M3
    carries that same shape into the **durable** store (SQLx migration +
    repository: `games.invitation_token_hash` — **`BYTEA NOT NULL` holding
    exactly 32 digest bytes** (Stage 2.8; raw SHA-256 output at rest, no
    textual encoding), plus the Stage 2.7
    recovery-only `games.invitation_token_encrypted` column — the
    **AES-256-GCM envelope** of multiplayer.md §8.8 (Stage 2.8): 61-byte
    `BYTEA` = 1-byte key version || 12-byte CSPRNG nonce (96 bits) ||
    32-byte ciphertext || 16-byte tag, with AAD binding the ciphertext to
    `game_id` + creator `player_id` + `command_id` + key-version byte —
    the AAD's creator identity is reconstructed from the matched
    `create_requests` row's authenticated `player_id` (never from
    `game_players`, which carries no creator marker), with fail-closed
    consistency checks (multiplayer.md §8.8, Stage 2.9);
    one server-managed data key from server configuration — externally
    provisioned, stable across restarts, never silently replaced at
    startup, fail-closed on missing/invalid key when durable recovery is
    enabled, never in the database or logs, decrypted solely on the §8.8
    create-replay path — and the `create_requests` record; no plaintext
    column, no
     plaintext in logs or snapshots — the runtime redaction audit extends
     from the in-memory server to the persistence path); **durable pending
     draw-offer state (rev. 4 / ADR-0005 §12, §14A D-11):**
     `games.pending_draw_offer_player_id` +
     `games.pending_draw_offer_created_at_version` (nullable pair, CHECK
     both-or-neither, composite FK to `game_players (game_id,
     player_id)` — the offerer is always a seated player),
     `GameRecord.pending_draw_offer: Option<PendingDrawOffer>` with
     `created_at_version` = the game version immediately **before** the
     offer-creation bump; the pair is set/cleared **atomically with the
     version bump and the command record** (§5.5 rule 10, §8.2 step 11 —
     cancellation, decline, acceptance, offer-clearing moves,
     termination); `load_game`/`load_active_games` reconstruct it
     identically across restart with **no new restart
     transition/version**; the file adapter mirrors the same fields; **CreateGame ack
     recovery** (Stage 2.7, multiplayer.md §8.8): a lost `CreateGame` ack
    — including after a server restart — is replayed as a **semantically
     identical ack** (Stage 2.8) from the durable `create_requests` +
     encrypted column, returning the original `game_id` and token without
     re-issuance — **rev. 4 / ADR-0005 §11:** the token and `GameId` are
     repository-generated, the same-key/same-payload retry returns the
     **original** token value including after restart, a different payload
     ⇒ `DUPLICATE_COMMAND`, and missing/invalid recovery-key configuration
     fails closed (no substitute key, no re-issuance fallback); the
     plaintext token exists only in transient memory and the token-bearing
     `CreatedGame` result/ack — never in `GameRecord`, durable storage,
     logs, or snapshots; retention rules
   §7.6/§7.8 (finished games retained indefinitely — no automatic
   archival or deletion, owner-approved decision #3, 2026-12-14)
   **coordinated with the encrypted-token retention** (Stage 2.9,
   multiplayer.md §7.3/§8.8): `invitation_token_encrypted` is retained
   at least as long as the corresponding `create_requests` record and is
   never nulled while semantic `CreateGame` replay is promised; §9.6
   lifecycle-bound token invalidation does **not** expire the idempotency
   record or the ciphertext — redemption validity and recovery retention
   are distinct; PG test
   policy §12.1.
 - **Dependencies:** P3-M2; **ADR-0005 rev. 5** (preserving the full
   approved rev. 3 and rev. 4 history — §11 CreateGame generation and
   recoverable creation result, §12 durable pending-draw-offer state,
   **§13 transactional-outbox notification intent**; §11/§12
   **owner-approved 2026-12-16** round 49, **§13 owner-approved 2026-12-19**
   round 55) and owner approval of the §14A
   decisions **D-6…D-10** (durable
   ack representation, rejected-command policy, file-adapter CreateGame
   idempotency, repository transaction ownership/method boundaries, raw
   payload-hash storage — all **owner-approved 2026-12-15**, round 45),
   **D-11** (durable pending draw-offer state — owner-approved 2026-12-16,
   round 49), **D-12** (transactional-outbox notification intent —
   owner-approved 2026-12-19, round 55, with the §14B amendments **AM-1…AM-4**
   approved the same day), and the in-place rev. 4 amendments to D-3/D-5/D-9;
    D-3 `GameRecord` placement is also load-bearing and approved the same
    day. Approval of ADR-0009 / D-1 / D-2 / D-4 / D-5 did **not** imply
    approval of ADR-0005 or D-3; the 2026-12-15 round-45 approval covers
    ADR-0005 rev. 3, D-3, and D-6…D-10 as a package; the 2026-12-16
    round-49 approval covers ADR-0005 rev. 4 and D-11; the 2026-12-19
    round-55 approval covers ADR-0005 rev. 5 §13, D-12, and AM-1…AM-4 as a
    package — **and covers documentation and plan finalization only, not
    M3.2 implementation**. **P3-M3.1b was
    implemented and accepted in Round 52; P3-M3.2 and all subsequent
   milestones still require separate owner authorization.**
- **Acceptance:** §12 rows 3, 6 green: transaction atomicity (any
  mid-transaction failure ⇒ no rows visible, no broadcast, no accepted
  ack — §8.5); seat uniqueness; idempotency-key replay returns the stored
  ack, different payload ⇒ `DUPLICATE_COMMAND`; concurrent stale command ⇒
  `STALE_VERSION` (step-9 expected-version check), and the step-11 SQL
  compare-and-swap is tested as the defensive persistence safeguard
  (§8.3); **concurrent identical retries** (same
  `(game_id, player_id, command_id)` + payload): the first commits, the
  second **replays the original stored result — not `STALE_VERSION`**
  (post-lock re-lookup, §8.2 step 5), with exactly one move and one
  version increment committed (§12 Concurrency row); concurrent duplicate
  insert ⇒ DB unique-constraint backstop (§8.4); an unhandled `23505`
  ⇒ transaction aborted, rolled back, fresh transaction replays the
  stored result or returns `DUPLICATE_COMMAND` (§8.4); deadlock/
  serialization failure ⇒ bounded retry with the original
   `command_id`/payload, no ack/publish before commit (§8.4); same-payload
   replay after ack loss is a no-op;    **CreateGame ack recovery**
   (Stage 2.7, multiplayer.md §8.8): a `CreateGame` retry after ack loss —
   and after a server restart — replays a **semantically identical ack**
   (Stage 2.8: same `command_id`, `version = 0`, `game_id`, and original
   token value; the outer `request_id` reflects the current request), with
   no second game and no second token; the AAD creator identity is
   reconstructed from `create_requests.player_id` and the §8.8
   consistency checks are tested (mismatched or missing `game_id` /
   `command_id` / creator-seat metadata, or a non-61-byte envelope ⇒
   recovery error, never a fallback to re-issuance — Stage 2.9);
   concurrent identical creates ⇒
   exactly one committed game (`create_requests` UNIQUE backstop, §8.4
   recovery); **encryption-envelope tests** (Stage 2.8, multiplayer.md
   §8.8): envelope layout (key-version || nonce || ciphertext || tag)
   round-trips; tag or AAD verification failure ⇒ recovery error, never a
   fallback to re-issuance; missing/invalid key configuration with durable
   recovery enabled ⇒ fail closed; file-
   adapter corruption ⇒ quarantine with the file byte-for-byte unchanged
   and no session created; restart reconstructs every non-terminal game
   from durable state (§7.5). **Rev. 9 acceptance additions (Stage 3.0):**
   `ack_payload` strict decoding — unknown `v` or parse failure ⇒ fail
   closed (`INTERNAL_ERROR`/`persistence`), never a fallback to
   re-derivation; the parsed ack's `version` equals `resulting_version` on
   every replayed row; an **accepted no-op** (processed-but-not-granted
   draw claim) is recorded and replayed with the **unchanged** version and
   no spurious transition/version bump/event (§7.3b); a **retried ordinary
   rejection** is re-validated against current state, not replayed from a
   stored row (§7.3c — P3-M2 parity); a test asserting **no stored ack
   payload contains a token** and `GameCreated` never appears in
   `ack_payload` (§7.3b security invariant); payload-hash duplicate
   detection via byte equality in both adapters (§7.3a); file-adapter
   CreateGame crash-window behavior — an interrupted creation leaves an
    unreachable orphan document, quarantined on restart, index entries
    never deleted, ack delivered only after both writes (§7.7/D-8).
    **Rev. 10 acceptance additions (Round 49 — ADR-0005 rev. 4):** a
    same-key/same-payload `CreateGame` retry returns the **original**
    `game_id` **and original invitation-token value**, including after a
    server restart (§11; semantic replay — serialized bytes not
    guaranteed); a same-key/different-payload retry ⇒ `DUPLICATE_COMMAND`;
    missing/invalid durable-recovery-key configuration fails closed (no
    substitute key, no re-issuance fallback); the token-bearing
    `CreatedGame` result derives no persistence serialization and a test
    asserts no plaintext token in `GameRecord`, durable rows, logs, or
    snapshots (§11); a pending draw offer **survives restart** and is
    reconstructed identically by `load_game` and `load_active_games`
    (§12); the offerer of a pending offer is always a **seated player**
    (composite-FK / transactional-invariant tests); the offer pair is
    set/cleared atomically with the version bump and command record —
    including on cancellation, decline, acceptance, offer-clearing moves,
    and termination — with **no new restart transition/version** (§12,
    §5.5 rule 10); the file adapter carries the same pending-offer fields
    with equivalent atomicity (§7.7).
    **Real-PostgreSQL integration tests are a P3-M3 acceptance requirement**
   (§12.1): the milestone must specify how a real PostgreSQL is provided
   (CI service container or Testcontainers) and pass against it —
   concurrent same-key `CreateGame` (exactly one committed game);
   same-key/different-payload ⇒ `DUPLICATE_COMMAND`; concurrent commands on
   the same game (stale ⇒ `STALE_VERSION`; concurrent identical retries ⇒
   post-lock replay); rollback (no rows visible, no ack, no broadcast);
   `23505` recovery; `40P01`/`40001` bounded retry; atomic persistence of
    game state + moves + command result + CreateGame recovery data +
    pending-draw-offer state; restart/
    reconnect recovery; token recovery after restart (original token value
    returned — rev. 4 §11) and fail-closed
     key-unavailable behavior; pending-offer reconstruction after restart
     (rev. 4 §12). **Rev. 11 / ADR-0005 rev. 5 additions (§7.3d, §14A D-12,
     §14B):** a mid-transaction failure leaves **no** `notification_outbox`
     rows visible; the terminal transition's `event` row is claimed and
     delivered **before** its `snapshot` row under a real PostgreSQL row lock
     (**AM-1** — not a simulated in-memory approximation); claim/lease-boundary
     tests (a reclaim whose token is re-read under a concurrent writer; a
     `mark dispatched` at the exact expiry boundary — equality ⇒ mark fails,
     reclaim succeeds); `create_game` inserts exactly one `version = 0`,
     `kind = 'event'` row and **no** outbox payload contains a plaintext
     invitation token. Mocks/fakes prove application logic only and
    never substitute for these. Test report states which guarantees were
    validated against **real PostgreSQL** vs the documented fallback (§12.1).

- **Milestone breakdown (Stage 3.0 proposal — nothing below is authorized
  until the P3-M3 gate above clears):**
  - **M3.0 — Design & contract approval (complete, 2026-12-15).** Scope:
    owner approval of ADR-0005
    rev. 3 + D-6…D-10 (+ D-3 type placement); this roadmap rev. 9 P3-M3
    entry. **Deliverable met: owner-approved 2026-12-15 (review-notes round
    45)** — recorded in ADR-0005, multiplayer.md §14A, and this roadmap.
    Exclusions: no code, no schemas, no dependencies. **Gate: P3-M3
    implementation (M3.1+) still requires separate owner authorization;
    the approvals alone do not start it.**
  - **M3.1 — Persistence types + repository abstraction (delivered
    2026-12-16, commit `8341afd`; accepted 2026-12-16 following M3.1b
    completion).** Scope:
    `GameRecord` (chess-models, D-3), `Transition`/`CommitResult`/
    `RepoError`, the four-method `GameRepository` trait (§7.2), §10 error
    mapping, unit tests against a fake in-memory repository. Exclusions: no
    real DB, no file I/O, no registry rewiring. Acceptance: trait + types
    compile clean under workspace clippy; fake-backed unit tests green.
    **Status (Round 53):** the original delivery diverged from ADR-0005
    rev. 4 in two places — `create_game` took a caller-supplied token and
    returned a bare `GameRecord` (§11 requires repository-generated
    identity + a recoverable `CreatedGame` result), and `GameRecord`
    carried no `pending_draw_offer` field (§12). Both divergences were
    resolved by the M3.1b corrections in commit
    `9ec0761d332beaa09774e215697849dbc30e0d3e`; the owner accepted P3-M3.1
    following independent review of that correction.
  - **M3.1b — Contract Conformance Corrections (accepted 2026-12-16, commit
    `9ec0761d332beaa09774e215697849dbc30e0d3e`).** Scope — narrow
    corrections of the delivered P3-M3.1 code to the ADR-0005 rev. 4
    contract, nothing else:
    **(a) CreateGame generation and recoverable creation result (§11):**
    `CreateGameRequest` drops the caller-supplied invitation token
    (command identity + semantic creation parameters only); `create_game`
    returns **`CreatedGame { record: GameRecord, invitation_token:
    InvitationToken }`** — a repository-boundary type owned by the
    game-server repository module, both fields `chess-models` types, no
    dependency on `registry::CommandAck` (the registry maps
    `CreatedGame` → `CommandAck::GameCreated`), and **no persistence
    serialization derives** on the token-bearing result; the repository
    generates the `GameId` and token inside the create transaction
    (idempotency lookup → generation → digest persistence → game +
    creator seat → idempotency record); a same-key/same-payload retry
    returns the **original** game identity **and original token value**
    (semantic replay — serialized bytes not guaranteed); a same-key/
    different-payload retry ⇒ `DUPLICATE_COMMAND`; the plaintext token
    exists only in transient memory and the `CreatedGame` result/ack.
    **Round 50 clarification:** the §11 durable-recovery requirements —
    AES-256-GCM envelope persistence, original-token recovery **after a
    real process restart** from the durable encrypted envelope, and
    fail-closed behavior on missing/invalid durable-recovery-key
    configuration — are contract requirements of the **durable adapters,
    not provable by the in-memory fake** (Round 47 documented
    limitations: no durable envelope, no AES-GCM, no key lifecycle);
    they are acceptance evidence of **M3.2** (PostgreSQL) and **M3.3**
    (file adapter), integrated in **M3.5**, and are **not** M3.1b
    deliverables or claims.
    **(b) Durable pending draw-offer state (§12):**
    `GameRecord.pending_draw_offer: Option<PendingDrawOffer>`; the fake
    repository stores/reconstructs it; `load_game`/`load_active_games`
    reconstruct it identically; the offerer-is-seated invariant and the
    atomic set/clear-with-version-bump semantics are encoded in the fake's
    write path and documented for the future adapters. **Exclusions —
    this is not M3.2 work:** no PostgreSQL adapter, no file adapter, no
    migrations or SQL, no registry rewiring, no transport/proto changes,
    no new dependencies, no encryption implementation (the fake exercises
    no AES-GCM envelope and no key-recovery configuration — durable-adapter
    concerns). Acceptance (Round 50, narrowed Round 51 — fake-repository
    evidence only):
    deterministic fake-backed unit tests prove
    1. repository-generated `GameId` and invitation token (`CreatedGame`);
    2. same-key/same-payload replay returns the **original** semantic
       creation result and the **original token value**, within the
       **same repository instance's** supported in-memory lifetime
       (single-instance semantic replay; no second handle involved);
    3. same-key/different-payload ⇒ `DUPLICATE_COMMAND`;
    4. no plaintext token in `GameRecord`, the fake's stored
       record/command representations, logs, or snapshots;
    5. pending-draw-offer persistence in `GameRecord` and reconstruction
       through `load_game` and `load_active_games`;
    6. offerer-is-seated validation;
    7. atomic pending-offer set/clear with the corresponding version bump
       and accepted-command record;
    8. pending-offer reconstruction via repository-handle reconstruction
       over shared test state: a second repository handle reading the
       **explicitly shared in-memory backing state** reconstructs the
       identical **pending-offer** state. This proves the repository's
       pending-offer reconstruction logic over shared test state — it is
       **not** a process-restart durability claim, and it must not be
       read as proving or requiring original-token recovery through a
       second fake handle: original-token recovery across an actual
       restart is durable-adapter acceptance evidence of **M3.2/M3.3**
       (§12.1 real-PG matrix; file adapter, §7.7), integrated in
       **M3.5**.
    Workspace `cargo fmt`/`clippy`/`test` green. **Gate (Round 54): M3.1b
     was explicitly authorized after the Round 49 review, implemented in
     commit `9ec0761d332beaa09774e215697849dbc30e0d3e`, independently
     reviewed, and accepted in Round 52 — M3.1b is complete and accepted.
     Acceptance of M3.1b does not authorize M3.2; M3.2 remains NOT
     AUTHORIZED and requires separate explicit owner authorization.**
   - **M3.2 — PostgreSQL adapter + migrations + transactional outbox intent
     (re-scoped in Round 55).** **Authoritative plan:**
     `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (stages **M1–M9**,
     §13), finalized against ADR-0005 **rev. 5** and multiplayer.md **rev. 11**.
     Scope: schema migrations for the **rev. 11 §7.3 schema** — raw 32-byte
     `BYTEA` payload hashes with `CHECK (octet_length(...) = 32)`,
     `ack_payload`, `resulting_version`, no `outcome`, the rev. 4
     pending-draw-offer pair + composite FK (ADR-0005 rev. 4 §12), and the new
     **`notification_outbox`** table with its `UNIQUE (game_id, version, kind)`,
     `CHECK (version <> 0 OR kind = 'event')`, and partial `idx_outbox_head`
     head index; `commit_transition` (full §8.2 sequence incl. the step-11
     atomic pending-offer set/clear and the step-11 outbox insert — one row
     non-terminal, **two** rows for a terminal transition per **AM-1** — READ
     COMMITTED, §8.4 retry/`23505` recovery); `create_game` (§8.8 transaction +
     envelope, rev. 4 §11 generation, **AM-3** version-zero event row);
     `load_game`/`load_active_games` (incl. pending-offer reconstruction); the
     durable **claim/reclaim/fencing** primitives (head-only claim by
     `version ASC, (kind = 'snapshot')::int ASC, id ASC`, `FOR UPDATE` without
     `SKIP LOCKED`, two-statement claim under READ COMMITTED, claim-token
     fencing, complementary expiry predicates with no equality gap);
      notification-dispatch coordination and the **completion boundary**
      (**Round 56 corrected** — dispatched only when **every** eligible
      connection has a terminal `Written`/`Disconnected` completion and **none**
      is `Failed`, or the eligible set is empty; `Failed` is non-terminal,
      retryable while the connection stays registered, and blocks the mark; the
      eligible set is recomputed under the lock at dispatch and captured as a
      fixed set; `W_c` is the **delivered** watermark); the **transport-neutral
      per-connection channel abstraction** with per-connection initialization
      and watermarks (**AM-4**) and the per-connection snapshot-capture
      ordering contract; **AM-2** client snapshot-version rejection semantics as
      documented contract; and the persistence/concurrency/real-PG tests.
      **Round 56 scope additions:** the claim `UPDATE` returns
      `RETURNING id, claim_token, claim_expires_at`; a **claim-token validation
      read-back** precedes every registry mutation and enqueue; the completion
       aggregation implements the all-eligible-terminal barrier with `Failed`
       blocking; the delivered-watermark definition (**R57-2 correction** —
       eligibility is the delivered watermark alone; the Round 56 "exclude a
       connection already delivered this row" rule is **withdrawn**); the
       **FIFO one-message-at-a-time writer contract** with exactly-once handle
       resolution and drain-halting on failure (**R57-1 correction** — the
       channel interface is exactly `push`/`take_one`/`resolve_all`, and the
       halt resumes only on a retry install or connection close); and test
       doubles covering a **"stuck"** mode plus the six-case per-connection
       ordering matrix. **Round 57 scope additions:** the `NotificationSink`
       channel interface pinned to exactly `push`/`take_one`/`resolve_all` (no
       `push_front`, no `take_all`); the retry enqueue targeting the **whole**
       recomputed eligible set (no per-row exclusion); and the test-matrix
       additions for watermark/duplicate-delivery, barrier-agreement, and the
       plan §8.3a per-connection sequence tests. **Round 58 scope additions:**
       the channel type carries internal `closed`/`wakeup` (`Notify`) state
       without a fourth public operation (**R58-3**); writer termination is
       classified `Failed`-until-lifecycle rather than `Disconnected`
       (**R58-2**); retry ordering relies on the one-outstanding-message
       invariant with the retry as the sole entry — no `push_front`
        (**R58-1**); and the test matrix gains the concurrent-worker reclaim-
        overlap test, the unexpected-writer-termination tests, and the
        wake-up/halt-resume tests. **Round 59 scope additions:** the writer's
        failure path implements the row-identity drain-continuation rule after
        `Failed` (R59-2) with the defensive assertion for an impermissible
        successor and no busy loop; the completion barrier aggregates outcomes
        per `(row, connection)` (R59-3) rather than per single attempt; the
        one-outstanding-message invariant is stated per channel with the
        queued-vs-in-flight distinction (R59-1); and the test matrix gains the
        reclaim-overlap-with-failed-in-flight test (plan §8.3a sequence 8,
        §14) and the pair-aggregation test. **Round 60 scope additions:** the
        game's outbox dispatcher owns a process-local `PairCompletionRegistry`
        implementing the seven R60-1 rules — `Pending` registration for every
        `c ∈ E` inside the claim critical section before any `push` (monotone
        no-op merge), per-party `record` immediately after resolution, the
        monotone/commutative `Pending < Failed < Disconnected < Written` merge,
        the no-lock barrier read treating an **absent entry as terminal**, the
        five cleanup cases, and the `L_game` → registry → channel lock order —
        with **no new `OutboxMessage` field, no schema change, and no fourth
        public channel operation**; and the one-outstanding-message bound is
        corrected to **no finite maximum** for same-row duplicates under the
        concurrent-worker reclaim overlap, with **bound-independent**
        correctness (R60-2), bounded only operationally (IC-6, IC-9, IC-10,
        P3-M4).
      Exclusions: no file adapter, no registry integration changes beyond the
     post-commit projection, **no WebSocket writer task, socket writes,
     completion callbacks, or connection lifecycle integration** (P3-M4 — see
     the P3-M4 entry), no client UI work, no distributed locks or multi-instance
     safety claims (R13 process-local locking only). Acceptance: the
     real-PostgreSQL test list above (§12.1, incl. the rev. 10 and **rev. 11**
     additions) green **against a real PostgreSQL instance**; mocks not accepted
     as proof of PG semantics; plus the plan's §14 test matrix (claim/lease
     boundary tests, terminal event-before-snapshot ordering under a real row
     lock, rollback leaves no outbox rows, version-zero row + token absence,
     crash-window and duplicate-delivery expectations). **Durable-adapter
     evidence proven here (Round 50 — moved out of M3.1b):** AES-256-GCM envelope
     round-trip and envelope-layout validation (§8.8); AAD and authentication-tag
     verification failures ⇒ recovery error, never re-issuance;
     missing/invalid durable-recovery-key configuration ⇒ fail closed (no
     substitute key, no re-issued token, no silent non-recoverable
     fallback); recovery of the **original** invitation token after an
     **actual server restart** (rev. 4 §11); PostgreSQL persistence and
      recovery tests for the pending-draw-offer pair (rev. 4 §12 — restart
      reconstruction, offerer-is-seated, atomic set/clear). **Gate (Round 55):
      the contract and implementation plan are finalized, but implementation is
      NOT AUTHORIZED — the owner must review and approve
      `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (including the IC-1…IC-14
      implementation choices, of which **IC-1** gates the P3-M4 design) before any
      M3.2 code is written. No stage of M1–M9 may start on documentation
      approval alone.
      **Gate (Round 56, updated 2026-12-19 — within rev. 11, no revision bump,
      no owner decision changed):** five contract-detail corrections were made
      to the Round 55 outbox design (completion barrier, claim-token read-back
      fencing, delivered watermark, per-connection delivery contract, and
      "the outbox is not an event log"); see the **Gate (Round 56)** above for
      the full text. The **M3.2 ↔ P3-M4 boundary is unchanged** and is now
      stated explicitly: M3.2 owns the durable intent, claim/reclaim with
      fencing and lease, per-connection channels, recipient recomputation,
      completion aggregation, the `NotificationSink` trait with the `Completion`
      enum and test doubles, per-connection initialization and watermarks, and
      the persistence/concurrency/real-PG tests; **P3-M4** owns real socket
       writes and completion callbacks, the WebSocket writer task, send timeout,
       half-open detection, connection lifecycle, and transport-level ordering
       enforcement. **P3-M3.2 implementation remains NOT AUTHORIZED** after these
       corrections — the owner's review and approval of the corrected contract and
       plan is still required.**
       **Gate (Round 57, updated 2026-12-19 — within rev. 11, no revision bump,
       no owner decision changed):** two contract-detail corrections were made
       to the Round 56 channel-drain and retry design — the
       `push`/`take_one`/`resolve_all` interface with the nine-item writer
       contract (R57-1) and watermark-only eligibility withdrawing the
       "exclude an already-delivered row" rule (R57-2); see the **Gate
       (Round 57)** above for the full text. The **M3.2 ↔ P3-M4 boundary is
       unchanged**: M3.2 owns the transport-neutral channel abstraction, retry
       eligibility, completion aggregation, and the test doubles; **P3-M4**
       owns socket writes, completion callbacks, and transport-level ordering
       enforcement. **P3-M3.2 implementation remains NOT AUTHORIZED** after
       these corrections — the owner's review and approval of the corrected
               contract and plan is still required.**
        **Gate (Round 58, updated 2026-12-19 — within rev. 11, no revision bump,
        no owner decision changed):** three contract-detail corrections were made
        to the Round 56/57 retry and completion design — retry ordering via the
        one-outstanding-message invariant with the retry as the sole entry
        (R58-1), disconnect vs writer-termination classification (R58-2), and
        race-free writer wake-up via internal `closed`/`Notify` state without a
        fourth public operation (R58-3); see the **Gate (Round 58)** above for
        the full text. The **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2 owns the
        transport-neutral channel abstraction, retry eligibility, completion
        aggregation, and the test doubles; **P3-M4** owns socket writes,
        completion callbacks, and transport-level ordering enforcement.
         **P3-M3.2 implementation remains NOT AUTHORIZED** after these
         corrections — the owner's review and approval of the corrected contract
         and plan is still required.**
         **Gate (Round 59, updated 2026-12-19 — within rev. 11, no revision bump,
         no owner decision changed):** one contract-detail correction was made to
         the Round 56/57/58 failure design — under the concurrent-worker reclaim
         overlap, an in-flight message failing while a same-row reclaim duplicate
         is queued is resolved by the writer's row-identity drain continuation
         (R59-2), the invariant wording distinguishes queued from in-flight
         messages per channel (R59-1), and the barrier aggregates outcomes per
         `(row, connection)` (R59-3); see the **Gate (Round 59)** above for the
         full text. The **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2 owns the
         transport-neutral channel abstraction, retry eligibility, completion
         aggregation, and the test doubles; **P3-M4** owns socket writes,
         completion callbacks, and transport-level ordering enforcement.
          **P3-M3.2 implementation remains NOT AUTHORIZED** after these
          corrections — the owner's review and approval of the corrected contract
          and plan is still required.**
         **Gate (Round 60, updated 2026-12-19 — within rev. 11, no revision bump,
         no owner decision changed):** two contract-detail gaps in the Round 59
         design are closed — the per-`(row, connection)` aggregation rule names
         its shared mechanism, a process-local `PairCompletionRegistry` owned by
         the game's outbox dispatcher, with seven normative rules (registration
         under the claim critical section, per-party reporting, monotone/
         commutative merge, the no-lock barrier read with an absent entry
         terminal, attempt-agnostic association with no record-path fencing, the
         five cleanup cases, and the `L_game` → registry → channel lock order)
         and a durable/database-coordinated variant evaluated and rejected
         (R60-1); and the concurrent-worker reclaim overlap is stated to hold
         same-row duplicates with **no finite maximum** — unbounded in the worst
         case — with **bound-independent** correctness, bounded only
         operationally (R60-2); see the **Gate (Round 60)** above for the full
         text. No new `OutboxMessage` field, no schema change, and no fourth
         public channel operation are added. The **M3.2 ↔ P3-M4 boundary is
         unchanged**: M3.2 owns the transport-neutral channel abstraction, retry
         eligibility, completion aggregation (now including the registry), and
         the test doubles; **P3-M4** owns socket writes, completion callbacks,
         transport-level ordering enforcement, `send_timeout`, and half-open
         detection.
           **P3-M3.2 implementation remains NOT AUTHORIZED** after these
           corrections — the owner's review and approval of the corrected contract
           and plan is still required.**
           **Gate (Round 61, updated 2026-12-19 — within rev. 11, no revision bump,
           no owner decision changed):** two races inside the Round 60
           `PairCompletionRegistry` contract are closed — the barrier wake-up
           protocol is corrected to **enable-before-read** with an edge-hint/
           authoritative-state re-read and `notify_waiters()` required (`notify_one()`
           rejected) (R61-1); entry retirement is corrected to **merge-if-present /
           drop-if-absent** with **registration as the sole creator of entries**,
           which proves the registry is bounded by the number of **live** `(row,
           connection)` pairs (R61-2); and twelve required interleaving tests are
           added (R61-3) — see the **Gate (Round 61)** above for the full text.
           **No new IC** (IC-9 still bounds the barrier wait), no new
           `OutboxMessage` field, no schema change, no new dependency, and no fourth
           public channel operation. The **M3.2 ↔ P3-M4 boundary is unchanged**:
           M3.2 owns the transport-neutral channel abstraction, retry eligibility,
           completion aggregation and its registry, and the test doubles;
           **P3-M4** owns socket writes, completion callbacks, transport-level
           ordering enforcement, `send_timeout`, and half-open detection.
             **P3-M3.2 implementation remains NOT AUTHORIZED** after these
             corrections — the owner's review and approval of the corrected contract
             and plan is still required.**
           **Gate (Round 62, updated 2026-12-19 — within rev. 11, no revision bump,
           no owner decision changed):** the Round 61 barrier wake-up **protocol**
           is corrected against **Tokio 1.54.2** (`Cargo.lock` pins it; the IC-5
           verification step is discharged). `Notified` is **`!Unpin`** and
           `Notified::enable()` requires a `Pin<&mut Notified>`;
           `changed.notified()` **creates** the future and Tokio guarantees it
           receives every `notify_waiters()` call made **after creation** even
           before it is polled or enabled; `enable()` registers the future for
           **`notify_one()` only** and is **not required** for `notify_waiters()`;
           a completed future is **fused** and cannot be reused; and there is
           **no `Notified::disable()`** — unregistration happens on **drop**
           (R62-1). The protocol is renamed **"create-before-read"** (R62-2):
           create and `tokio::pin!` a **fresh** `Notified` before the aggregate
           read on every iteration, `enable()` only when the strategy also uses
           `notify_one()`, re-read after every wake-up, and hold **no lock across
           the create, the read, or the await**. R61-3 wording is corrected and
           **ten planned-not-executed implementation-level tests** are added to
           plan §14 (R62-3) — see the **Gate (Round 62)** above for the full text.
           **The no-lost-wakeup guarantee is not weakened and no new IC is
           introduced** (IC-9 still bounds the barrier wait and its existing
           condition is preserved); no new `OutboxMessage` field, no schema change,
           no new dependency, and no fourth public channel operation. The **M3.2 ↔
           P3-M4 boundary is unchanged**: M3.2 owns the transport-neutral channel
           abstraction, retry eligibility, completion aggregation and its registry
           (now including the create-before-read wait loop), and the test doubles;
           **P3-M4** owns socket writes, completion callbacks, transport-level
           ordering enforcement, `send_timeout`, and half-open detection.
             **P3-M3.2 implementation remains NOT AUTHORIZED** after these
             corrections — the owner's review and approval of the corrected contract
             and plan is still required.**
           **Gate (Round 63, updated 2026-12-19 — within rev. 11, no revision bump,
           no owner decision changed):** the completion barrier's **wait
           condition** is reconciled with the Round 56 rule that `Failed` is
           **non-terminal and blocks the mark**. The barrier waits while **any
           aggregate is non-terminal (`Pending` or `Failed`)** — `N ≠ ∅` — **not**
           "while the aggregate is still `Pending`" (R63-1). Four mutually
           exclusive states are now defined normatively in the plan §7.2:
           **(1) satisfied** (`E` empty or `N = ∅`) ⇒ attempt the fenced mark;
           **(2) waiting on `Pending`** ⇒ do not mark, keep waiting, bounded by
           IC-9; **(3) waiting on `Failed`** ⇒ do not mark, **keep waiting**,
           bounded by IC-9, for an overlapping retry's `record` to merge
           `Written`/`Disconnected` into the **same** entry via the lattice max,
           which moves that connection into the terminal set and notifies
           `changed`; **(4) wait bound exceeded (IC-9)** ⇒ `resolve_all(Failed)`
           on queued handles, then abort **without marking** — the row stays
           undispatched and reclaimable, and **no `Failed` aggregate is treated as
           a successful terminal completion**. The mark predicate is collapsed to a
           **single** condition `N = ∅` (**R63-2**): "every recipient terminal" and
           "none is `Failed`" are the same test under the lattice
           `Pending < Failed < Disconnected < Written`. Registration over an
           existing `Failed` entry is a **no-op** — never reset to `Pending`
           (**R63-3**), distinct from the `record` path (R61-2: merge-if-present,
           drop-if-absent). **Ten planned-not-executed barrier state-machine
           tests** are added to plan §14 (R63-3), each stating registry state,
           barrier result, mark result, and cleanup behavior, plus a new
           interleaving sequence in plan §8.3a. **Preserved:** OD-1 and AM-1…AM-4;
           **R13 single-instance / process-local unchanged**; R59-3 shared pair
           aggregation; R60-1 `PairCompletionRegistry` ownership and monotone
           aggregation; R60-2 unbounded overlap; R61-1's race conclusion; R61-2
           retirement; and the R62 **create-before-read** protocol — only its wait
           **predicate** changes. **No new IC** is introduced: IC-9 still bounds
           the barrier wait, its existing condition is preserved, and it now
           governs **both** waiting states; no new `OutboxMessage` field, no
           schema change, no new dependency, and no fourth public channel
           operation. The **M3.2 ↔ P3-M4 boundary is unchanged**: M3.2 owns the
           transport-neutral channel abstraction, retry eligibility, completion
           aggregation and its registry (now including the four-state barrier
           decision), and the test doubles; **P3-M4** owns socket writes,
           completion callbacks, transport-level ordering enforcement,
            `send_timeout`, and half-open detection.
              **P3-M3.2 implementation remains NOT AUTHORIZED** after these
              corrections — the owner's review and approval of the corrected contract
              and plan is still required.**
            **Gate (Round 65, 2026-12-20 — owner-approved amendment OD-12,
            *within rev. 11, no revision bump*):** one **new** owner decision,
            **OD-12**, amends the game lifecycle/result invariant to
            `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL` —
            `Finished` requires a result; `WaitingForPlayers`, `Ready`, and
            `Active` require `result IS NULL`; **archival is a post-finish
            transition that retains the original result** and never creates,
            clears, or changes one; the `result` enum (`white_win`, `black_win`,
            `draw`, `cancelled`) is unchanged. A SQL `CHECK` enforces the
            relationship and the application transition logic preserves it.
            Recorded in **multiplayer.md rev. 11** (§5.1, §5.3, §7.3, §7.4, §7.7,
            §7.8, §8.3 and new **§14C**), **ADR-0005 rev. 5** (§7, §8), and
            `overview.md` (§4, §8). **OD-1, AM-1…AM-4, D-1…D-12, and the §14
            decisions #1–#7 are preserved verbatim.** **OD-2…OD-11 were never
            issued**; the gap is recorded in review-notes.md round 65 (§60) and
            is not filled retroactively. The corrected `CHECK` shipped in
            `d8d617c` (`crates/game-server/migrations/0001_init.sql` line 18:
            `CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS
            NOT NULL))`) with four real-PostgreSQL tests appended to
            `crates/game-server/tests/schema.rs`. **Preserved:** the 83-line
            migration is not rewritten and no second migration is added; no
            probe-schema cleanup; no change to `crates/game-server/src/repository/
            transition.rs` (already rejects terminal states); no protocol/protobuf,
            dependency/manifest, or CI change. **This round is documentation and
            constraint reconciliation only** — **no `Finished → Archived`
            transition is implemented**, M2 and M4–M9 remain unauthorized, and
            **P3-M3.2 is not claimed complete**. Round history:
            review-notes.md round 65 (§60).
  - **M3.3 — File adapter + restart recovery.** Scope: per-game documents,
    the CreateGame idempotency index with ordered writes + orphan
    quarantine (D-8), corruption quarantine, `load_active_games` startup
    reconstruction (§7.5). Exclusions: no PG work, no multi-process
    claims. Acceptance: file-adapter restart/crash-window tests green;
    token-envelope tests shared with M3.2 (round-trip, layout validation,
    AAD/tag verification failures, fail-closed key configuration) pass on
    the file path; file-adapter persistence/recovery tests including
    original-token recovery after restart and pending-draw-offer
    reconstruction on the file path (rev. 4 §12 counterpart, §7.7).
  - **M3.4 — Registry integration.** Scope: the in-memory `GameRegistry`
    becomes a post-commit projection/cache over the repository; P3-M2
    in-memory behavior preserved as the dev/test default; §8.2 step 12→13
    ordering enforced (publish only after commit). Exclusions: no transport
    changes (P3-M4), no new public API. Acceptance: full existing
    `game-server` suite green unchanged; registry restart-rebuild tested.
  - **M3.5 — Integration, concurrency, failure & recovery acceptance.**
    Scope: the complete P3-M3 acceptance list (above) executed end-to-end,
    including the real-PG matrix, failure injection, ack-loss replay, and
    restart recovery; **integrated recovery coverage across the
    implemented adapters (Round 50): CreateGame semantic replay +
    original-token recovery after a real restart, envelope/key-lifecycle
    behavior, and pending-draw-offer reconstruction proven end-to-end on
    both the PostgreSQL and file paths**; final test report per §12.1.
    Exclusions: no scope growth beyond P3-M3. Acceptance: all P3-M3
    acceptance criteria green; report states real-PG coverage honestly.
- **Exclusions:** no `game_events` table (§6.5 — 4-point rationale;
  audit/event replay deferred); no `events.jsonl`, operation envelopes, or
  CRC framing (superseded, §1.2); no Redis (§11.2).

### P3-M4 — WebSocket transport & production-readiness gate

> **Round 55 boundary note (documentation only).** M3.2 (rev. 11 / ADR-0005
> rev. 5 §13) owns the **transport-neutral** side: the outbox schema and
> transactional intent insertion, durable claim/reclaim and fencing
> primitives, dispatch coordination and the completion boundary, the
> per-connection channel abstraction, and the per-connection initialization /
> ordering contract — implemented and tested **without** a real socket.
> **P3-M4 owns the transport side:** the actual WebSocket **writer task**, socket
> write operations, **completion callbacks** feeding the M3.2 completion
> boundary (`Written`/`Disconnected` per eligible connection), connection
> lifecycle integration, and **transport-level enforcement** of the M3.2
> ordering contract. P3-M4 must not assume WebSocket write completion already
> exists inside M3.2, and M3.2 must not pretend it does. The client-side
> requirements are fixed here as contract: **AM-2** rejects a snapshot whose
> version is lower than the client's applied game version, and retries may
> duplicate delivery — client deduplication and snapshot recovery restore
> correctness. **IC-1** (the SQLSTATE/constraint-name surface exposed by M3.2)
> gates the P3-M4 design and must be resolved before M4 work starts. The
> milestone's own scope, dependencies, acceptance, and owner gate below are
> otherwise unchanged.
>
> **Round 56 boundary note (documentation only, within rev. 11).** The
> boundary above is **unchanged** and is now stated exhaustively so neither side
> can duplicate or skip the other's work:
> - **P3-M3.2 (M3.2) owns:** the durable notification intent; durable
>   claim/reclaim with fencing, lease, and the claim-token read-back
>   validation; per-connection FIFO delivery channels; recipient-set
>   recomputation and completion aggregation implementing the **all-eligible-
>   terminal barrier** (`Failed` blocks); the delivered-watermark definition;
>   the `NotificationSink` **trait** plus the `Completion` enum and its test
>   doubles (including a **"stuck"** mode); per-connection initialization and
>   watermarks (AM-4); and the persistence / concurrency / real-PostgreSQL
>   tests. An M3.2 `Written` outcome is a **test-double outcome** modelling
>   socket-write completion — the barrier semantics are fully validated with
>   **no transport**.
> - **P3-M4 owns:** real socket writes and their completion callbacks, the
>   WebSocket writer task, send timeout, half-open detection, connection
>   lifecycle, and **transport-level enforcement** of the ordering contract —
>   supplying the real sink behind the same trait, with the **same** `Completion`
>   enum and the **same** barrier rule. P3-M4 must not reimplement the barrier;
>   M3.2 must not assume real socket completion.
> - **The liveness trade-off is now explicit and load-bearing for P3-M4:** a
>   persistently `Failed` connection blocks that game's whole outbox head (head-
>   only claim ⇒ later versions wait). This is bounded by **P3-M4's** send
>   timeout and half-open detection closing the connection, and is observable
>   through M3.2's `attempts` and `claim_expires_at` (IC-10). P3-M4 must not
>   assume a stalled head resolves itself.

- **Scope:** axum `GET /ws/game` route (subprotocol `chess.v1.protobuf`,
  upgrade-time authentication via `SessionVerifier` §9.2, single-use
  ticket path `?ticket=` for WebViews §9.2.2 with log-redaction hygiene);
  snapshot/subscribe race mechanism (§6.3); logical-subscription fan-out
  per `(game_id, player_id)` with multi-device support (§6.4 — no
  `replaced` event; disconnect never forfeits); `ConnectionReady`;
  commit-then-publish ordering (§8.2 step 12 → 13); `packages/web` server
   composition root (custom axum router + `DioxusRouterExt` mount +
   `/healthz`); **operational limits at the axum boundary** (owner-approved
   decision #7, §11.1: conservative WebSocket message-size caps,
   per-connection message/request rate limits, maximum concurrent
   connections — thresholds selected, documented, and tested in this
   milestone; no values are fixed by the documentation stage); E2E harness
   with two real WS clients (`tokio-tungstenite` as dev-dependency only,
   §3).
- **Dependencies:** P3-M2 + P3-M3 (incl. **M3.2** outbox + channel
  abstraction per ADR-0005 rev. 5 §13 / multiplayer.md rev. 11 §7.3d, and
  resolution of **IC-1**); ADR-0001 approval (still **Proposed**).
- **Acceptance:** §12 rows 7–8 green: upgrade auth matrix (cookie ok,
  ticket ok, ticket replay ⇒ rejected, expired ticket ⇒ rejected);
  full game to checkmate over two WS clients; drop/reconnect with snapshot
  resync from the client watermark (§6.2); multi-device fan-out delivers
  committed state changes to all subscriptions; server restart ⇒
  reconnect + snapshot consistent with durable state (harness
  re-authenticates with its seeded dev credential — multiplayer.md §9.3,
  §14 #6; not automatic session recovery); duplicate
  `command_id` after ack loss handled idempotently.
- **Owner gate:** P3-M4 may be built and tested against the in-memory
  verifier, but **production readiness additionally requires the resolved
  real auth provider** (owner-approved decision #1, §9.5/§14, ADR-0009)
  **and the operational limits of owner-approved decision #7** (§11.1:
  message-size caps, per-connection rate limits, max concurrent
  connections — selected, documented, and tested at this milestone).

- **Files/crates (all of P3):** `crates/chess-models`,
  `crates/chess-protocol`, `crates/game-server`, `packages/web` (server
  feature), `packages/api`.
- **Risks:** axum WS under `dx serve` proxying (P0 spike S-S1 mitigates);
  PostgreSQL availability in CI (§12.1 documented fallback); protoc/prost
  version drift (protobuf-check job + pinned version docs); ticket-issuance
  coupling with the future real provider (abstraction per ADR-0009).

## P4 — Multiplayer MVP (playable, 2D, browser E2E)

- **Objective:** **MVP milestone** — two humans play a complete standard
  game online from two browsers, with reconnect and resync.
- **Release status (clarified round 14):** P4 is a **development/test
  MVP** — two-browser local play against the in-memory dev/test verifier
  (§9.3) — **not** a production-shippable release. Production readiness
  additionally requires the resolved real auth provider (owner-approved
  decision #1, multiplayer.md §9.5/§14, ADR-0009), which lands in **P5**.
  The phase sequence and gates are unchanged: P3-M4 may be built and
  tested against the dev/test verifier; shipping to real users waits for
  P5.
- **Scope:** online lobby (private create + join by sharing the
  single-use **invitation token** — owner-approved decision #5,
  multiplayer.md §9.6/§14, 2026-12-14; the public `game_id` is the lookup
  identifier, not the join secret; a lobby list is an optional
  convenience), `GameConnection` client state machine
  (`Connecting → Ready → Syncing → Live`, §6.6) in `packages/ui`, online
  board mode wired to the WS pipeline (optimistic apply + rollback,
  version-gap resync via `RequestSync` from the client watermark, §6.2),
  draw offer / response / cancel UI (§5.5), chess-rule draw claims
  (§5.6), resignation, reconnection after refresh (persisted
  `(game_id, last_applied_version)`), minimal guest profile display,
  **browser E2E suite** (two contexts, full game, refresh-reconnect).
- **Dependencies:** P2 (board stack), P3 (server, incl. P3-M4).
- **Files/crates:** `packages/ui`, `packages/web`, `packages/api`.
- **Acceptance:** two browsers play to checkmate; refresh mid-game resumes
  via `RequestSync` from the watermark (§6.2/§6.6); draw offer round-trip
  (offer → accept ⇒ `Finished(draw)`; decline; cancel; an accepted move
  cancels a pending offer); resignation ends the game for the opponent;
  opponent disconnect does **not** forfeit (no clocks, §5.2) and the game
  resumes on reconnect; multi-device: the same player from two devices
  stays in sync via one subscription (§6.4); **browser E2E green in CI**
  (headless Chromium, two contexts).
- **Exclusions:** spectators, clocks, chat (§13).
- **Tests:** multiplayer.md §12 browser-E2E row + controller rollback
  tests.
- **Risks:** optimistic-move divergence handling; WS cookie behavior in the
  dev proxy (P0 spike); E2E flakiness (deterministic seeds, health gates).

## P5 — Real authentication provider and accounts

> PostgreSQL moved **earlier**: the PG adapter, migrations, and the §8.2
> transaction sequence land in **P3-M3** (multiplayer.md §7.1/§11.1
> make PostgreSQL authoritative from the first production deployment).
> P5 is now the **auth-provider** phase only.

- **Objective:** registered accounts and a real session provider behind
  the existing `SessionVerifier`/`AuthProvider` abstraction (ADR-0009,
  §9.1) — **without changing the protocol** and without re-plumbing
  persistence.
- **Dependencies:** P3-M4 (transport + ticket issuance exist), P4
  (product value); the deferral of the real provider to P5 is
  owner-approved (decision #1, multiplayer.md §9.5/§14, ADR-0009 rev. 2);
  **provider selection** is the open decision that gates this phase.
- **Scope:** provider integration (registration/login/logout, session
  lifecycle) implementing `AuthProvider`; session store; guest→user
  upgrade path; credential storage per the chosen provider (e.g. Argon2id
  if password-based — proposal, not a decision); WebView ticket issuance
  (§9.2) needs no change beyond swapping the verifier implementation.
- **Files/crates:** `packages/api` (auth server functions),
  `crates/game-server` (`security` module), `packages/ui` (auth screens).
- **Acceptance:** register→login→play→relog→game history persists (PG,
  from P3-M3); session revocation works; WS upgrade works via cookie and
  via ticket against the **real** provider; the in-memory verifier is
  rejected under the production flag (§9.3).
- **Tests:** auth unit/integration, session lifecycle, provider-swap
  safety (abstraction and protocol unchanged).
- **Risks:** provider choice unresolved until P5 (deferral approved,
  decision #1 — selection is this phase's entry gate); session-store
  migration path from the dev verifier.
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

Redis presence/matchmaking scale-out (multiplayer.md §11.2 seams — Redis
is **excluded from the initial release**, §13; revisit only with owner
approval), cross-node relay, player ratings, correspondence controls, chat,
spectator features, clocks + any future claim-penalty policy, PGN
import/export (deferred per decision D4c; the former "Phase 5" pointer is
obsolete — P5 is now the auth-provider phase), analysis board
(engine-backed), i18n. Each is promoted to a phase only with its own
acceptance criteria.

---

## Cross-phase rules

- Every phase (and every P3 milestone) ends with: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --all-features`,
  `cargo test --workspace`, `dx check` (where applicable) — all green.
- One phase (or one bounded milestone) per execution
  (`prompts/02-phase-execution.md`).
- **Owner-approval gate (all phases):** no phase or milestone — including
  P2, P4, P7, and P8 — starts without explicit project-owner approval;
   the rev. 10 architecture documents as a whole remain Proposed / pending
   owner approval (no status changed at Round 45). The seven Phase 2 owner
   decisions in multiplayer.md §14
  were **approved 2026-12-14** (recorded in this roadmap rev. 4 and the
  ADR revisions below); that approval covers the decisions, **not** the
  ADRs or the documents themselves. Separately, **ADR-0003 rev. 3 and
  ADR-0006 rev. 4 were explicitly approved 2026-12-14** (round 21),
   satisfying the P3-M1 architecture-decision gate. The Stage 2.5 proposals
   in multiplayer.md §14A (D-1…D-5) became binding **only with owner
   approval**: D-1/D-2/D-4/D-5 were **approved 2026-12-15** (ref
   `0a3ddab`; Stages 2.6/2.7 had updated D-2/D-4/D-5 in place with the ack
   contract, event envelope, first-frame ordering, and bearer token
   semantics, and amended D-5 with the §8.8 recovery-column note), and D-3
   was **approved 2026-12-15** (round 45). The Stage 3.0 additions D-6…D-10
   were likewise **approved 2026-12-15** (round 45), together with ADR-0005
    rev. 3. The Round 49 amendments — **ADR-0005 rev. 4** (§11/§12), §14A
    **D-11**, and the in-place rev. 4 amendments to D-3/D-5/D-9 — were
    **approved 2026-12-16** (round 49, documentation only). The Round 55
    decisions — **OD-1 (Option A, the transactional outbox)**, §14A **D-12**,
    **ADR-0005 rev. 5 §13**, and the §14B amendments **AM-1…AM-4** — were
    **approved 2026-12-19** (round 55, documentation only). These approvals
    cover the decisions and ADR-0005 rev. 3/rev. 4/rev. 5 — **not**
    the overall documents, and **not** P3-M3 implementation. **P3-M3.1b was
    implemented and accepted in Round 52; P3-M3.2 and subsequent milestones
    still require separate owner authorization — and the Round 55 approval
    covers documentation and plan finalization only, not M3.2 code.**
- Approval gates: **P0** required ADR approvals (0001/0003/0007 at the
  time); **P1** required the ADR-0002 library decision specifically;
  **P3** requires, per milestone: M1 — ADR-0003 rev. 3 + ADR-0006 rev. 4
  (**both Approved 2026-12-14** — gate satisfied);
   M2 — ADR-0009 rev. 2 (+ ADR-0003 rev. 3 / ADR-0006 rev. 4 carried);
   M3 — ADR-0005 **rev. 5** **and** the §14A decisions D-6…D-10 **+ D-11
   + D-12**
   (rev. 3 + D-6…D-10 approved 2026-12-15, round 45; rev. 4 §11/§12 + D-11
   and the D-3/D-5/D-9 in-place amendments approved 2026-12-16, round 49;
   rev. 5 §13 + D-12 + AM-1…AM-4 approved 2026-12-19, round 55 —
   design-approval gate satisfied; D-3 `GameRecord` placement load-bearing
    and approved 2026-12-15; implementation still requires separate owner
    authorization); M4 — ADR-0001;
   **P3-M4 production readiness**
   additionally requires the resolved real auth provider (owner-approved
   decision #1, multiplayer.md §9.5/§14, ADR-0009) **and** the operational
   limits of owner-approved decision #7 (§11.1); **P5** requires the
    provider-selection decision (§14 decision #1 — deferral approved,
    selection open); **P6** requires the ADR-0008 engine decision
    specifically. Current ADR statuses (2026-12-19, Round 55): 0002, 0003
    (rev. 3), 0005 (**rev. 5** — rev. 3 approved 2026-12-15, rev. 4
    approved 2026-12-16, rev. 5 approved 2026-12-19), 0006 (rev. 4), 0007, and 0009 (rev. 2)
    **Approved**; 0001, 0004, 0008 **Proposed**; §14A D-1…D-12 **all
    approved** (D-1/D-2/D-4/D-5 ref `0a3ddab`; D-3 and D-6…D-10
    round 45, 2026-12-15; D-11 and the D-3/D-5/D-9 in-place rev. 4
    amendments round 49, 2026-12-16; D-12 round 55, 2026-12-19) plus the
    §14B amendments **AM-1…AM-4** (round 55, 2026-12-19) — recorded in review-notes
    round 55 (round 49 for the earlier snapshot; round 45 for the earlier
    snapshot; round 41 for the earlier
    snapshot; round 21 for the earlier
    decision-approval snapshot; round
    12 for the 2026-12-13 snapshot; Stage 2.5 confirmed the same set, no
    status changed). No
    licensing or engine decision may be assumed from earlier documents.
- The browser E2E multiplayer test is a **P4 (MVP) gate**, not deferred to a
  later phase; P7 re-runs it against bundled WebView targets where feasible.
  **P6** requires ADR-0008.

---

## Milestone mapping (rev. 2 → rev. 3)

The Phase 2 consolidation task used provisional labels (P2-1…P2-3) for the
server work; multiplayer.md rev. 3 references `P3-M1…P3-M4`. This
roadmap's **P0–P9 numbering is canonical**; rev. 2's phase structure is
preserved and P3 is subdivided into the milestones multiplayer.md rev. 3
already references (§4.6, §9.5, §12.1) and ADR-0005 rev. 2 / ADR-0009 use.
**No competing roadmap is introduced.**

| Rev. 2 / provisional label | Roadmap rev. 3 | What changed |
|---|---|---|
| P2-1 — models & protocol envelopes | **P3-M1** | `chess-models` becomes pure data (no `chess-core` dep); envelopes move out of models into new `crates/chess-protocol` (Protobuf over `prost-build`, committed generated code, protobuf-check CI job, pinned `protoc` docs) |
| P2-2 — app foundation | **P3-M2** | clocks, penalty ledger, `EventSink`, JSON envelopes dropped (§13); draw-offer policy §5.5 + claim granted/inadmissible §5.6 replace the rev. 2 outcome-A–D flows; auth behind the `SessionVerifier`/`AuthProvider` abstraction (ADR-0009) |
| P2-3 — persistence | **P3-M3** | `events.jsonl` / operation envelopes / CRC framing / round-10 classes A–C replaced by the relational schema (§7.3) + §8.2 transaction sequence; PostgreSQL authoritative (moved forward from rev. 2 P5); no `game_events` table (§6.5) |
| — (new) | **P3-M4** | WebSocket transport (`/ws/game`, subprotocol `chess.v1.protobuf`, upgrade-time auth, ticket path) + production-readiness gate; the real auth provider is the owner decision that closes it |
| rev. 2 P4 — MVP (spectators, clocks, `hello.last_seq`) | **P4** | spectators/clocks removed; draw-offer/claim/resignation UX, §6.6 client state machine, `RequestSync` watermark resync added; MVP definition (two browsers, reconnect, browser E2E gate) unchanged |
| rev. 2 P5 — accounts + PostgreSQL | **P3-M3 + P5** | PostgreSQL moved to P3-M3; P5 becomes the real auth provider + account lifecycle only |
| rev. 2 P9 — Redis scale-out | **P9** | Redis excluded from the initial release (§13); remains an unscheduled backlog seam (§11.2) |

## Revision history

| Rev | Date | Change |
|---|---|---|
| 1 | 2026-12 | Initial phase plan P0–P9. |
| 2 | 2026-12 | Post architecture review (rounds 1–11): P3 monolith with envelopes/penalty ledger; P5 accounts + PostgreSQL. |
| 3 | 2026-12-13 | Phase 2 consolidation per multiplayer.md rev. 3: P3 split into P3-M1…M4 with per-milestone scope/dependencies/acceptance/exclusions; P4 rewritten (spectators/clocks dropped, §5.5/§5.6/§6.2/§6.6 flows); P5 becomes real auth provider only (PostgreSQL moved to P3-M3); P9 Redis marked excluded; approval gates extended to ADR-0009 + §9.5 owner gate; P1 draw-claim references updated §5.7→§5.6 with status note; milestone mapping table added. Status remains Proposed / pending owner approval. |
| 3a | 2026-12-13 | Documentation reconciliation (Stage 1): PGN located in the P9 backlog (the former "deferred to Phase 5" pointer obsolete — P5 is now the auth-provider phase); P4 owner decision #5 annotated with the invitation-token recommendation (pending owner decision); owner-approval gate extended to every phase. Status unchanged: Proposed / pending owner approval. |
| 4 | 2026-12-14 | Stage 2.0 — record the owner-approved Phase 2 decisions (multiplayer.md §14, approved 2026-12-14): P3-M1 scope notes the resolved invitation-token shapes (§9.6) and the approved protoc-pinning policy (decision #2); P3-M2 scope/acceptance add invitation-token issuance/verification/single-use and creator-selected color (White default, decisions #4/#5); P3-M3 scope adds hash-only token persistence and the approved retention decision #3; P3-M4 scope/gate add the operational limits of decision #7; P4 lobby uses the invitation token; P5 entry gate reworded (deferral approved, provider selection open); cross-phase approval gates and ADR status list updated to ADR-0003 rev. 3 / ADR-0006 rev. 4 / ADR-0009 rev. 2 (all still Proposed); contract references updated to multiplayer.md rev. 4. Status unchanged: Proposed / pending owner approval. |
| 5 | 2026-12-14 | Stage 2.5 — documentation reconciliation (multiplayer.md rev. 5): P3-M2 scope/acceptance bounded per multiplayer.md §14A D-5 (256-bit recommendation with ≥128-bit CSPRNG floor, URL-safe representation, hash-only storage boundary shape with durable persistence deferred to P3-M3, lifecycle-bound expiry with no independent TTL, failed-assignment non-consumption, full token test matrix, no production-readiness promise); version-negotiation pinning (major 1 / minor 0, §14A D-4) added to P3-M2 scope; command-surface/event-set completeness (§14A D-1/D-2 — `CancelGame`, `CommandAccepted`, lifecycle events) noted as proposed owner decisions that land in P3-M2 only if approved; P3-M3 scope notes that the hash-only boundary shape lands durably here (`games.invitation_token_hash`); the "hash-only persistence" vs "no persistence" contradiction in P3-M2 resolved (boundary shape now, durable store P3-M3); contract references updated to multiplayer.md rev. 5; P3 status line fixed (P3-M1 complete). Status unchanged: Proposed / pending owner approval. |
| 6 | 2026-12-14 | Stage 2.6 — protocol-contract consistency review (multiplayer.md rev. 6): P3-M2 scope/acceptance updated with the unified ack contract (every accepted command acks exactly once with `command_id` + post-transition `version`; `GameCreated`/`DrawClaimResult` gain both fields, `MoveApplied` payload `version` reserved; rejection ⇒ `Error`; replay ⇒ stored ack — §4.4), the `GameEvent` envelope identity (outer `game_id` + `version`; payloads carry actor/transition fields only; fan-out assembles the envelope — §4.2/§6.4), bearer invitation redemption + hashing contract (32 random bytes, URL-safe base64 without padding, SHA-256 over the raw decoded bytes with the `"chess.invitation-token.v1"` prefix, no slow password hash — §9.6/§14A D-5), and the first-frame validation sequence (undecodable frame ⇒ close with no `Error`; absent version ⇒ major 0; major mismatch terminal; minor mismatch accepted; pre-`ConnectionReady` frame processed — §4.5 rules 6–7/§14A D-4); §14A D-2/D-4/D-5 updated in place in multiplayer.md — all still proposed; contract references updated to multiplayer.md rev. 6; P3-M1 gate note extended. Status unchanged: Proposed / pending owner approval. |
| 7 | 2026-12-15 | Stage 2.7 — CreateGame idempotency and state-transition consistency review (multiplayer.md rev. 7): P3-M2 scope/acceptance add the CreateGame idempotency path (in-memory `create_requests` map keyed by `(player_id, command_id)`, recovery-only encrypted token element, byte-for-byte ack replay without re-issuance — multiplayer.md §8.8), the draw-decline transition (decline clears `pending_draw_offer`, version +1, `DrawOfferResponded { accepted: false }`, stored-ack retry — §5.5 rule 9), and terminal-move delivery (`MoveApplied` followed by the authoritative `Snapshot` at the same version; snapshot is the sole authoritative source of `result`; no client-side finalization — §4.4/§6.2/§6.4); P3-M3 scope/acceptance add the `create_requests` table, the `invitation_token_hash` + recovery-only `invitation_token_encrypted` columns (AES-256-GCM, server-managed data key, never plaintext), and create-replay recovery testing incl. after restart (§7.3/§8.8); §9.6 bearer-wording residue (rev. 5 "not the one being seated" clause) marked superseded and the domain-separation wording corrected (cross-domain-confusion resistance; collision resistance remains a SHA-256 property); §14A D-5 amended in place (recovery column), still proposed; stale `§8.2 steps 3, 6` references corrected to steps 3, 5; contract references updated to multiplayer.md rev. 7. Status unchanged: Proposed / pending owner approval. |
| 8 | 2026-12-15 | Stage 2.8 — invitation-recovery cryptography and idempotency-contract finalization (multiplayer.md rev. 8): P3-M3 scope/acceptance pin the AES-256-GCM encryption envelope for `games.invitation_token_encrypted` (61-byte `BYTEA` = 1-byte key version ‖ 12-byte CSPRNG nonce (96 bits) ‖ 32-byte ciphertext ‖ 16-byte tag; AAD binds the ciphertext to `game_id` + creator `player_id` + `command_id` + key-version byte, reconstructed at decryption, not stored) and the key lifecycle (externally provisioned via config/secret store, stable across restarts, never silently replaced at startup, fail-closed on missing/invalid key when durable recovery is enabled, never in the database or logs, backup/recovery an operator responsibility, rotation deferred but envelope-ready; honest boundary — AES-GCM does not protect against compromise of both the database and the key; single-instance deployment); the `invitation_token_hash` representation pinned as PostgreSQL `BYTEA NOT NULL CHECK (octet_length = 32)` (raw SHA-256 output at rest) with the explicit §9.6 verification procedure (decode URL-safe base64 → 32-byte length check → prefixed SHA-256 → constant-time fixed-size compare → raw token never stored/logged); the rev. 7 "byte-for-byte" ack-replay wording replaced everywhere by the **semantic replay** contract (identical `command_id`, creation `version = 0`, `game_id`, and original `invitation_token` value; serialized bytes not guaranteed; outer `request_id` reflects the current request) — wire-byte replay evaluated and rejected (multiplayer.md §8.8 alternative 4); new P3-M3 acceptance item: encryption-envelope tests (layout round-trip, tag/AAD failure ⇒ recovery error not re-issuance, fail-closed key config). P3-M2 remains in-memory; P3-M3 owns durable encrypted-token recovery and the PostgreSQL schema — milestone boundaries unchanged. Contract references updated to multiplayer.md rev. 8. Status unchanged: Proposed / pending owner approval. *(**Stage 2.9 amendments, 2026-12-15 — within rev. 8:** AAD creator-identity reconstruction pinned to `create_requests.player_id` with fail-closed consistency checks and a byte-for-byte AAD-identity requirement (multiplayer.md §8.8; P3-M3 scope/acceptance); encrypted-token retention coordinated with the `create_requests` idempotency record and the semantic-replay guarantee, redemption validity distinguished from recovery retention (multiplayer.md §7.3/§7.8/§8.8; P3-M3 scope/acceptance); `BYTEA(32)` notation corrected to the normative §7.3 DDL reference; stale rev. 7 live references updated to rev. 8. Documents remain at rev. 8; status unchanged. Round history: review-notes.md round 28.)* |
| 9 | 2026-12-15 | Stage 3.0 — P3-M3 persistence design finalization (multiplayer.md rev. 9, documentation only): P3-M3 restructured into the gated milestone breakdown **M3.0–M3.5** (design/contract approval → persistence types + repository abstraction → PostgreSQL adapter + migrations → file adapter + restart recovery → registry integration → integration/concurrency/failure/recovery acceptance), each with scope, exclusions, dependencies, acceptance, deliverables, and a stop-and-review gate — **no milestone is authorized by this design stage**; dependencies updated from "ADR-0005 rev. 2 approval" to **ADR-0005 rev. 3 approval** plus the proposed §14A decisions **D-6…D-10** (durable ack representation — versioned-JSON `game_commands.ack_payload`, accepted no-ops record the unchanged version, `GameCreated` never stored; rejected-command policy — `outcome`/`error_code` removed, recorded rows = accepted/processed commands, P3-M2 parity; file-adapter CreateGame idempotency — `<data>/create_requests/<player_id>/<command_id>.json` index, ordered writes, orphan quarantine; repository transaction ownership — the adapter owns the full §8.2 sequence, `record_command_result` removed, `list_open_games`/`GameSummary` deferred to P4; raw payload-hash storage — `BYTEA(32)` in both tables, file adapter lowercase hex, canonicalization unchanged) and D-3 `GameRecord` placement; the P3-M3 scope/acceptance updated to the rev. 9 §7.3 columns and §7.2 four-method trait; **real-PostgreSQL integration testing pinned as a P3-M3 acceptance requirement** (§12.1 — CI provisioning is an implementation choice the milestone must specify; mocks never prove PG locking/transaction semantics); SQL-driver/async-trait/AES-GCM-crate selection explicitly classified as an implementation choice, not an owner decision; the §9.6/§8.8 invitation-token contract is preserved verbatim (no architecture-level token-recovery change is proposed); approval-gate list and ADR status snapshot updated (0009 rev. 2 / D-1 / D-2 / D-4 / D-5 Approved 2026-12-15; 0005 rev. 3, D-3, D-6…D-10 Proposed); contract references updated to multiplayer.md rev. 9. Status unchanged: Proposed / pending owner approval. Round history: review-notes.md round 41. *(**Round 45 owner-approval record, 2026-12-15 — within rev. 9:** the owner approved **ADR-0005 rev. 3** together with §14A **D-3** and **D-6…D-10** (documentation only). Recorded in ADR-0005, multiplayer.md (§14A + §15), and this roadmap (P3-M3 gate, dependencies, M3.0 marked complete, owner-approval gate, approval-gate list, ADR status snapshot). All §14A decisions D-1…D-10 are now approved. **P3-M3 implementation remains unauthorized** — the milestone still requires separate owner authorization; the overall multiplayer architecture and this roadmap remain **Proposed**. No technical substance of ADR-0005 rev. 3 or D-3/D-6…D-10 changed; no code, dependencies, migrations, schemas, or `.proto` files touched. Round history: review-notes.md round 45.)* |
| 10 | 2026-12-16 | Round 49 — owner-approved P3-M3 persistence-contract amendments (**documentation only**): dependencies updated from "ADR-0005 rev. 3 approval" to **ADR-0005 rev. 4** (preserving the full approved rev. 3 history) plus §14A **D-11**; contract references updated to multiplayer.md rev. 10. **Decision A (ADR-0005 rev. 4 §11):** the repository owns generation of the new `GameId` and invitation token during initial creation; `CreateGameRequest` carries no caller-supplied token; `create_game` returns a recoverable **`CreatedGame { record, invitation_token }`** (repository-boundary type — no `registry::CommandAck` dependency, no persistence serialization on the token-bearing result); the repository owns the complete CreateGame transaction (idempotency lookup, generation, digest + encrypted-envelope persistence, game + creator seat, idempotency record, original-result recovery); a same-key/same-payload retry returns the **original** game identity and **original token value**, including after restart; a different payload ⇒ `DUPLICATE_COMMAND`; the plaintext token lives only in transient memory and the token-bearing result/ack — never in `GameRecord`, durable storage, logs, or snapshots; the encrypted-envelope contract, key lifecycle, AAD binding, and hash-only verification are preserved; missing/invalid recovery-key configuration fails closed. **Decision B (ADR-0005 rev. 4 §12, §14A D-11):** pending draw offers are **durable authoritative state** — `games.pending_draw_offer_player_id` + `pending_draw_offer_created_at_version` (nullable pair, both-or-neither `CHECK`, composite FK to `game_players (game_id, player_id)` — offerer always seated); `GameRecord.pending_draw_offer: Option<PendingDrawOffer>` with `created_at_version` = the version immediately before the offer-creation bump; set/cleared atomically with the version bump and command record (cancellation, decline, acceptance, offer-clearing moves, termination); reconstructed identically by `load_game`/`load_active_games` across restart with no new restart transition/version; the file adapter mirrors the fields. §14A D-3/D-5/D-9 amended in place; D-6/D-7/D-8/D-10 and all security/lifecycle/version contracts unchanged. **Milestone changes:** P3-M3.1 (commit `8341afd`, 2026-12-16) marked **delivered but NOT accepted** (contract divergences above); new gated stage **P3-M3.1b — Contract Conformance Corrections** inserted (scope limited to the two approved contract corrections; excludes adapters/migrations/registry/transport/new dependencies); M3.2 schema reference updated to the rev. 10 §7.3 schema and gated on M3.1b review; P3-M3 scope/acceptance/dependencies/real-PG matrix updated (rev. 4 §11/§12 items). **P3-M3.1b and P3-M3.2 remain unauthorized** — separate owner authorization required after Round 49 review; the overall multiplayer architecture and this roadmap remain **Proposed**. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. Round history: review-notes.md round 49. *(**Round 50 reconciliation, 2026-12-16 — within rev. 10:** documentation-only reconciliation of the P3-M3 entries against ADR-0005 rev. 4 / multiplayer.md rev. 10: M3.1b acceptance restated as fake-only checks, with the durable-adapter evidence (AES-256-GCM envelope round-trip/layout validation, AAD/tag verification failures ⇒ recovery error, fail-closed recovery-key configuration, original-token recovery after an **actual** restart, PostgreSQL and file pending-draw-offer persistence) integrated into M3.2/M3.3 acceptance and M3.5 per the Round 47 documented fake-repository limitations; **M3.1 remains not accepted and the M3.1b/M3.2 gates are unchanged — both remain unauthorized**; live companion references in overview.md, ADR-0003, ADR-0006, and ADR-0009 reconciled from rev. 8/rev. 9 to rev. 10 (historical references preserved), and the overview §10 decision-index rows aligned with the ADR status snapshot below. No code, dependencies, migrations, schemas, or `.proto` files touched. Round history: review-notes.md round 50.)* |
| 10a | 2026-12-16 | Round 52 — P3-M3.1 and P3-M3.1b acceptance (**documentation only**): the owner accepted both milestones following independent review of commit `9ec0761d332beaa09774e215697849dbc30e0d3e` (parent `aab3c62`, 2026-12-16). P3-M3.1 (persistence types + repository abstraction, commit `8341afd`) is now accepted; the two divergences identified in Round 49 (caller-supplied token / bare `GameRecord` return; missing pending-draw-offer field) were resolved by the M3.1b corrections. P3-M3.1b (contract conformance corrections) is now accepted: the fake repository generates `GameId` + token, stores only digests, returns original record + token on replay, enforces offerer-is-seated, and reconstructs pending-offer state. **M3.2 remains NOT AUTHORIZED** — PostgreSQL adapter and all subsequent milestones require separate owner authorization. ADR-0005 rev. 4 and multiplayer.md rev. 10 unchanged; all approved owner decisions preserved. Full-workspace all-features test run could not complete (missing system GTK/XDO libraries for frontend binaries — environmental, unrelated to the backend changes); targeted backend validation all green. Status remains Proposed. Round history: review-notes.md round 52. |
| 11 | 2026-12-19 | Round 55 — P3-M3.2 persistence/outbox contract finalization (**documentation only**): the owner approved five decisions — **OD-1 Option A (the transactional outbox)** and **AM-1…AM-4** — recorded in **ADR-0005 rev. 5 §13** and **multiplayer.md rev. 11** (§6.2, §6.4, §7.2, §7.3 DDL, new §7.3d, §7.4 invariants, §8.2 steps 11/13, §8.8 step 6, §14A **D-12**, new **§14B**). Dependencies updated from "ADR-0005 rev. 4 approval" to **ADR-0005 rev. 5** (preserving the rev. 3 and rev. 4 history) plus §14A **D-12** and §14B **AM-1…AM-4**; contract references updated to multiplayer.md rev. 11. **M3.2 re-scoped:** schema migrations now cover the **six-table** rev. 11 §7.3 schema including **`notification_outbox`** (`UNIQUE (game_id, version, kind)`, `CHECK (version <> 0 OR kind = 'event')`, partial `idx_outbox_head`), transactional intent insertion inside the owning transaction (one `event` row non-terminal; **two** rows — event then snapshot — for a terminal transition per **AM-1**), the version-zero `create_game` row (**AM-3**), head-only claim by `version ASC, (kind = 'snapshot')::int ASC, id ASC` under `FOR UPDATE` (no `SKIP LOCKED`) with claim-token fencing and a two-statement claim sampling PostgreSQL time after the row lock, the **completion boundary** (dispatched only after a terminal `Written`/`Disconnected` completion per eligible connection — never on in-memory queue acceptance), the transport-neutral per-connection channel abstraction with per-connection initialization and watermarks (**AM-4**), **AM-2** client snapshot-version rejection, and the persistence/concurrency/real-PG tests. The finalized implementation plan is **`docs/architecture/plans/p3-m3.2-postgres-outbox.md`** (stages M1–M9; acceptance criteria §5 items 1–16; implementation choices IC-1…IC-14, of which IC-1 gates P3-M4). **P3-M4 boundary restated:** M3.2 owns the transport-neutral side; P3-M4 owns the WebSocket writer task, socket writes, completion callbacks, connection lifecycle integration, and transport-level enforcement of the M3.2 ordering contract; P3-M4 depends on M3.2 + IC-1 resolution. New **Gate (Round 55)** recorded: this approval covers **documentation and plan finalization only** — **P3-M3.2 implementation remains NOT AUTHORIZED** pending the owner's review and approval of the finalized contract and plan; P3-M4 and later milestone boundaries are intact; all previously approved owner decisions and the accepted M3.1/M3.1b boundaries are preserved. No code, dependencies, migrations, schemas, or `.proto` files touched. Status remains Proposed. Round history: review-notes.md round 55 (§51). |
| *(within 11)* | 2026-12-19 | **Round 56 corrections — *within rev. 11, no revision bump, no owner decision changed***: five contract-detail corrections to the Round 55 P3-M3.2 outbox design, recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 (§6.4, §6.5, §7.3d, §7.4, §14A D-12), and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`. **R56-1** — the completion barrier was too weak ("mark dispatched when ≥1 per-connection completion is terminal"): with ≥2 eligible connections, one `Written` and one `Failed` could mark the row dispatched while an eligible connection never received the notification. Corrected: mark iff the eligible set is empty, **or** every eligible connection is terminal (`Written`/`Disconnected`) **and none is `Failed`**; `Failed` is non-terminal, retryable while the connection stays registered, and **blocks** the mark; there is no partial-success mark. Recovery is **retry**, and the Round 55 claim that "`Failed`-only with no written peers is recoverable by client gap detection" is **withdrawn** (a device with no later message cannot detect a gap). **R56-2** — the fencing proof was repaired: the Round 55 implication that a stale worker's registry write and enqueue are prevented by a failed mark is **withdrawn** (both precede the mark). The claim `UPDATE` now returns `claim_token`, validated by a **read-back before any registry mutation or enqueue**; the enqueue is fenced by that validation plus the process-local lock, not by the mark. A stale worker's failed mark records no completion, and the earlier enqueue is an idempotent duplicate under AM-2. **R56-3** — `W_c` is the **delivered** watermark (highest version `v` with a terminal completion for **every** row of version ≤ `v`), so a connection `Written` for a terminal version's event row stays eligible for that version's **snapshot** row; otherwise it would apply the terminal event but never receive the snapshot carrying `result`. The eligible set is recomputed under the lock at dispatch and captured as a **fixed set**; a connection already delivered this row is excluded from its retry set. **R56-4** — a normative **per-connection delivery contract**: FIFO, one message at a time, exactly-once handle resolution, a write failure resolves `Failed` and **halts that connection's queue** until the earlier message resolves, close/termination resolves every pending handle `Disconnected`. Ordering is stated at **both** the outbox-row and per-connection levels, with the invariant *no later snapshot may be written on a connection while an earlier terminal event for that connection is unresolved*; the explicit liveness trade-off (a persistently `Failed` connection blocks that game's whole outbox head, bounded by P3-M4 send timeout / half-open detection) is recorded, and M3.2 test doubles must support a **"stuck"** mode. **R56-5** — the **outbox is not an event log**: it stores delivery and recovery payloads, is keyed by delivery state rather than an append-only event sequence, holds at most one event and one snapshot row per version, and has **no replay-from-outbox recovery path**; canonical history remains `games` + `game_moves` + `initial_fen`. multiplayer.md §6.5 point 1's "§8.2 step 12" reference is corrected: the intent is inserted **inside** the transition transaction (step 11), with in-memory state advancing at step 13. **M3.2 scope additions:** claim `RETURNING id, claim_token, claim_expires_at`; the claim-token validation read-back step; the all-eligible-terminal barrier with `Failed` blocking; the delivered-watermark definition; the FIFO writer contract with failure halting the queue; and test doubles covering the "stuck" mode plus the six-case per-connection ordering matrix. **P3-M4 boundary unchanged and made explicit:** M3.2 owns the durable intent, claim/reclaim with fencing and lease, per-connection channels, recipient recomputation, completion aggregation, the `NotificationSink` trait with the `Completion` enum and test doubles, per-connection initialization and watermarks, and the persistence/concurrency/real-PG tests; **P3-M4** owns real socket writes and completion callbacks, the WebSocket writer task, send timeout, half-open detection, connection lifecycle, and transport-level ordering enforcement; an M3.2 `Written` outcome is a test-double outcome modelling socket-write completion, so the barrier is fully validated with no transport. **OD-1 and AM-1…AM-4 unchanged** (AM-1's application strengthened, its decision text preserved). No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 56 (§52). |
| *(within 11)* | 2026-12-19 | **Round 57 corrections — *within rev. 11, no revision bump, no owner decision changed***: two contract-detail corrections to the Round 56 channel-drain and retry design, recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 (§6.4/§7.4), and `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (§3.2/§3.3/§3.4/§7.3/§8.3/new §8.3a/§9.2/§14). **R57-1** — the channel drain interface and writer contract made exact: the Round 56 `take_all` wording is replaced by a three-operation interface — `push` (append under `L_game`), `take_one` (the writer takes exactly one message, no lock held), and `resolve_all(completion)` (resolve every queued handle exactly once) — and the nine-item per-connection writer contract is made explicit: obtain-one, in-flight isolation, success ⇒ `Written` and continue, failure ⇒ resolve `Failed` and **halt that connection's drain** (resume only on a retry install or close), successors stay queued and unresolved, the retry lands ahead of any successors (provably the sole entry under head-only claim, so no `push_front` is added), disconnect resolves in-flight + queued exactly once `Disconnected` (queued via `resolve_all`, the in-flight handle via the writer path or its `Sender` drop), and cancellation/termination resolves in-flight + queued exactly once. This supersedes the loose "halts until the earlier message resolves" wording in `multiplayer.md` §6.4/§7.4 and ADR-0005 §13. **R57-2** — eligibility is the delivered watermark alone: the Round 56 "exclude a connection with a recorded terminal completion for the row being dispatched" rule is **withdrawn**; eligibility is `E = { c : c registered AND W_c < V }` **alone**, so a connection `Written` for a terminal version's event row still has `W_c = V - 1 < V` and remains in the retry set for **both** the event row (a duplicate deduplicated per AM-2) and the snapshot row; duplicate-tolerant retry is the sole recovery path, and the per-connection ordering invariant is enforced by head-only claim, the corrected barrier, and the writer halt — **not** by exclusion. Concrete per-connection operation sequences added to the plan (§8.3a); test matrix extended (plan §14). `multiplayer.md` carried **no** exclusion claim, so only the writer-drain wording in §6.4/§7.4 needed tightening. **M3.2 scope additions:** the `NotificationSink` channel interface pinned to exactly `push`/`take_one`/`resolve_all` (no `push_front`, no `take_all`); the retry enqueue targeting the whole recomputed eligible set (no per-row exclusion); and the test-matrix additions for watermark/duplicate-delivery, barrier-agreement, and the §8.3a per-connection sequence tests. **P3-M4 boundary unchanged:** M3.2 owns the transport-neutral channel abstraction, retry eligibility, completion aggregation, and the test doubles; **P3-M4** owns socket writes, completion callbacks, and transport-level ordering enforcement. **OD-1 and AM-1…AM-4 unchanged** (AM-2's application strengthened — duplicate-tolerant retry is the sole recovery path). No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 57 (§53). |
| *(within 11)* | 2026-12-19 | **Round 58 corrections — *within rev. 11, no revision bump, no owner decision changed***: three contract-detail corrections to the Round 56/57 retry and completion design, recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 (§6.4/§7.4), and `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (§2.6/§3.3/§3.4/§7.2/§8.1/§8.3/§8.3a/§9.2/§14). **R58-1** — retry ordering made implementable: the "retry lands ahead of any successors" claim is **retracted** (ordinary FIFO `push` appends and never overtakes a queued successor); the invariant is made explicit and normative — **at most one outstanding outbox message per (physical connection, game subscription) channel** — enforced by head-only outbox claim, the completion barrier, and one message per `(row, connection)` per dispatch attempt, so a retry is the **sole** entry while its row's earlier message is unresolved or a successor is queued; the only two-message state is the concurrent-worker reclaim overlap (worker A enqueues, lease expires before completion, worker B reclaims and enqueues the duplicate), fenced by claim-token read-back and mark fencing, deduplicated per AM-2, FIFO-safe; the AM-4 init snapshot is the channel's **first frame**, preceding every outbox row message; no `push_front` or fourth channel operation is added; the artificial-successor retry test sequence is rewritten to the actual permitted state and the failure, retry, duplicate-delivery, and writer-halt tests are retained. **R58-2** — disconnection and writer termination distinguished: a dropped `oneshot::Sender` proves only that the channel/writer is gone (cancellation or panic can also drop it); **actual physical disconnect** is the connection lifecycle removing the connection under `L_game` and resolving every queued and in-flight completion handle exactly once `Disconnected` — the **only** terminal-success case; an **unexpected writer cancellation or panic while still registered** resolves the in-flight handle `Failed` (non-terminal, blocks the mark) and leaves queued handles unresolved until the lifecycle (owner of the writer's join handle) restarts the writer (queued retained; drain resumes) or removes the connection (all handles resolve `Disconnected`); the all-eligible-terminal barrier is unchanged. **R58-3** — writer wake-up defined race-free: `ConnectionChannel` carries internal `closed: bool` and `wakeup: Notify` state guarded by the queue mutex (**not** a fourth public operation — the interface remains `push`/`take_one`/`resolve_all`): `push` enqueues under the mutex then notifies; the writer takes one message when present and otherwise blocks on the notification and re-checks; the close path sets `closed` under the mutex then notifies; the writer drains until the queue is empty before waiting, so one stored permit suffices and there is no lost-wakeup race. **OD-1 and AM-1…AM-4 unchanged** — AM-1 and AM-4 applications *clarified*, not changed (R58-1/R58-3). No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 58 (§54). |
| *(within 11)* | 2026-12-19 | **Round 59 corrections — *within rev. 11, no revision bump, no owner decision changed***: one contract-detail correction to the Round 56/57/58 failure design, recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 (§6.4/§7.4), and `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (header/§2.7/§3.3/§3.4/§7.2/§8.3/§8.3a/§9.2/§14). The concurrent-worker reclaim overlap leaves the writer's failure transition incomplete: worker A's in-flight message can fail while reclaiming worker B's same-row duplicate is already queued, so the Round 58 unconditional writer halt stranded that duplicate until a later lease expiry installed a new message, and the "queue is provably empty at retry time" claim was false in that interleaving. **R59-1** — invariant wording made exact: "at most one outstanding outbox message" distinguishes **queued** messages from the writer's **in-flight** message; normal-operation bound is at most one outstanding message per `(physical connection, game subscription)` channel; the concurrent-reclaim bound adds a bounded number of **same-row** duplicates (this bound is corrected by R60-2); the bound is **per channel**, not per row and not per game; the AM-4 init snapshot remains the channel's first frame; FIFO and AM-1 ordering preserved. **R59-2** — writer drain continuation after `Failed` (**replaces** the Round 58 unconditional halt): after resolving `Failed`, the writer takes the next message once via `take_one()` and compares its **outbox row identity** (`game_id`, `version`, `kind` — already carried on `OutboxMessage`; the failed identity is writer-local; no interface change, no fourth public operation): queue empty ⇒ effective halt (blocks on the wake-up notify, connection stays registered, next attempt lease-driven); same row identity ⇒ permitted same-row reclaim duplicate ⇒ write and continue; different row identity ⇒ legitimate successor of an already-dispatched row ⇒ write and continue (reachable only when the failed row's pair aggregate reached `Written` via another attempt, since `Failed` is non-terminal and blocks the barrier, and `Disconnected` removes the channel); an impermissible successor cannot occur under head-only claim — a **defensive assertion** whose violation pushes the message back via `push()` (append, never reorder) and halts; **no busy loop** — each `take_one()` removes one message and the failed message is never retried by the writer. **R59-3** — per-`(row, connection)` outcome aggregation at the barrier: **any attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒ `Disconnected`; else `Failed`; else `Pending`**; a stale worker's `Failed` never overrides a peer's `Written`; a stale worker's mark attempt returns 0 rows (token fencing); the writer records each resolution under the message's row identity so the barrier reads the aggregate; deduplication remains per AM-2. **M3.2 scope additions:** the writer's failure path implements the row-identity drain-continuation rule with the defensive assertion and no busy loop; the completion barrier aggregates outcomes per `(row, connection)`; and the test matrix gains the reclaim-overlap-with-failed-in-flight test (plan §8.3a sequence 8, §14), the pair-aggregation test, and the updated writer-failure and ordering tests. **OD-1 and AM-1…AM-4 unchanged** — AM-1's application *clarified*, not changed (the drain continuation preserves strict terminal-event-before-snapshot ordering under the reclaim overlap). The **M3.2 ↔ P3-M4 boundary is unchanged**. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 59 (§55). |
| *(within 11)* | 2026-12-19 | **Round 60 corrections — *within rev. 11, no revision bump, no owner decision changed***: two contract-detail gaps in the Round 59 design are closed, recorded in ADR-0005 rev. 5 §13, multiplayer.md rev. 11 (§6.4/§7.4), and `docs/architecture/plans/p3-m3.2-postgres-outbox.md` (§2.8/§3.1/§3.3/§3.4/§6.2/§7.2/§8.3/§8.3a/§9.2/§14). The Round 59 aggregation rule (R59-3) stated what the barrier must read but not how independent completion receivers share per-`(row, connection)` outcomes — the independent `oneshot::Sender<Completion>` handles carry no shared history, so a stale worker's receiver could observe only its own `Failed` — and the Round 59 reclaim-overlap bound asserted a *bounded* number of same-row duplicates, which the architecture does not enforce. **R60-1** — the aggregation rule gains a concrete shared mechanism: a **process-local `PairCompletionRegistry` owned by the game's outbox dispatcher** (M3.2 scope), keyed by the outbox row's `UNIQUE (game_id, version, kind)` triple **plus** the physical connection identity, holding a `PairOutcome` lattice `Pending < Failed < Disconnected < Written` plus a `changed: Notify`, with seven normative rules: (1) **registration** — a `Pending` entry for every `c ∈ E` inside the claim step's `L_game` critical section **before** any `push`, as a **monotone merge that is a no-op over an existing entry**; (2) **reporting** — every resolving party (writer success/failure, drain continuation, `resolve_all`, and the R58-2 cancellation-while-registered drop, recorded by the **connection lifecycle** that owns the writer join handle) calls `record(key, outcome)` under the registry mutex immediately after resolving, then notifies; (3) **merge** — the maximum over the lattice, **monotone and commutative**, so recording order is irrelevant and a stale `Failed` never lowers a peer's `Written`; (4) **barrier read** — a short mutex read per captured `c ∈ E` with **no other lock held**, waiting on `changed` while any aggregate is `Pending` (bounded by IC-9); an **absent entry is terminal** (unregistered ⇒ `Disconnected` per R58-2; registered ⇒ a peer already marked, cleanup (a) ran); *absent + registered + undispatched* **never arises** — asserted in tests; record **and** cleanup notify; (5) **attempt association** — the key is **attempt-agnostic**, per-attempt attribution stays in the durable `attempts` field and the claim-token history, and **no fencing is added on the record path** (the durable fence remains the token at the mark); (6) **cleanup** — (a) the marking worker removes that row's entries for **all** connections under `L_game` and notifies, (b) the disconnect critical section removes the disconnecting connection's entries under `L_game` (a reconnect is a new physical identity per AM-4), (c) lease expiry changes nothing, (d) cancellation records `Failed` and the entry persists until resolution or cleanup, (e) a restart leaves the registry **empty** with rows undispatched and reclaimable — **no durable state required**; a record racing a cleanup may re-insert a terminal entry that is never read and is removed when its row is marked; (7) **lock order** `L_game` → registry mutex → channel mutex, the registry mutex released **before** any `push` and a **leaf** on the record path, acyclic, with **no lock held across any await or notify**. **No new `OutboxMessage` field, no schema change, and no fourth public channel operation** — `ConnectionChannel` remains exactly `push` / `take_one` / `resolve_all`. **Option B (durable / database-coordinated pair state) evaluated and rejected**: it would add a schema change (against **OD-1**), a transaction-ownership question (the writer resolves outside any DB transaction), retry/replay logic, cleanup, and write amplification, with **no correctness gain** — under R13 single-instance the only consumer of the aggregate is the in-process barrier, and the durable source of truth is already the outbox row plus the claim token; a multi-instance migration (a P4 limitation) would replace the registry behind the **same barrier rule**. **R60-2** — the reclaim-overlap bound corrected: the architecture enforces **no finite maximum** on same-row duplicates; the count equals the number of dispatch attempts made while prior attempts are outstanding and the worst case is **unbounded** (a stuck writer lets every lease expiry install another duplicate); **correctness is bound-independent** — every duplicate is FIFO-appended, resolved exactly once, and merged by a monotone order-independent merge, so any count yields the same aggregate, barrier outcome, and AM-1 ordering, with exactly one registry entry per `(row, connection)` regardless of attempt count; bounding is **operational only** (IC-6 lease/worker count, IC-9 barrier wait bound, IC-10 `attempts` alerting, and P3-M4 `send_timeout`/half-open detection). **M3.2 scope additions:** M3.2 owns the process-local `PairCompletionRegistry` and its seven rules, plus the test-matrix additions in plan §14 (registration precedes `push` under `L_game`; monotone no-op merge; record-then-notify; barrier read with no lock held; absent-entry terminality for both causes and the never-arises invariant; cleanup notifications; lock-order/leaf assertions; restart with an empty registry; plan §8.3 Cases A and B; simultaneous reporting; repeated reclaims with ≥2/≥3/≥8 duplicates; disconnect with multiple attempts; writer-cancellation recording; cleanup on mark; restart/recovery; no stale overwrite; no snapshot overtaking). **OD-1 and AM-1…AM-4 unchanged** — AM-1's application *preserved* (the ordering argument is now explicitly bound-independent); AM-2 unchanged; **R13 single-instance/process-local unchanged** (the registry is process-local and makes no multi-instance safety claim). The **M3.2 ↔ P3-M4 boundary is unchanged**. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 60 (§56). |
| *(within 11)* | 2026-12-19 | **Round 61 corrections — *within rev. 11, no revision bump, no owner decision changed***: two races inside the Round 60 `PairCompletionRegistry` contract are closed. **R61-1 — the barrier wake-up protocol is corrected:** the Round 60 claim that "record and cleanup notify, so no terminal transition is missed" is **necessary but not sufficient**; `notify_waiters()` wakes only waiters **already registered** at the call instant and stores **no permit** otherwise, while a `Notified` future is **not registered** until polled or `Notified::enable()` is called — so a notify issued between a barrier's aggregate read and its wait is **lost** (the barrier would block until IC-9). The barrier now uses **enable-before-read**: `enable()` the waiter **before** the read, `await` only while the aggregate is `Pending`, and **re-read after every wake-up** (the notify is an **edge hint**, the aggregate the **authoritative state**); `notify_waiters()` is **required** and `notify_one()` is **rejected** (one stored permit cannot serve N barrier waiters — the R58-3 single-permit channel argument does not transfer); **no lock is held across the enable, the read, or the `await`**; rejected alternatives recorded (`notify_waiters()` alone, `notify_one()` alone, a `watch`-based generation counter, tombstones). **R61-2 — entry retirement is corrected:** the Round 60 rule 6(e) allowance that a record racing a cleanup may re-insert a terminal entry "removed when its row is marked" is **false for a marked row** (a row is marked exactly once, so cleanup (a) never re-runs ⇒ a **permanent orphan**); `record` is now **merge-if-present, drop-if-absent** and **registration is the sole creator of entries**, so a dropped record loses **no wake-up and no information**; **no tombstones, no new field, no new lock, no lock-order change** (`record` stays a registry-mutex leaf), and each key is **created at most once and removed at most once** per process lifetime, which **proves** the registry is bounded by the number of **live** `(row, connection)` pairs. **R61-3 — twelve required interleaving tests** added to the plan's test matrix (§14, normative), each stating the expected registry state, barrier result, mark result, and cleanup result, plus two new sequences in the plan's interleaving appendix (§8.3a). Recorded in **ADR-0005 rev. 5 §13**, **multiplayer.md rev. 11** (§6.4, §7.3d, §7.4 invariant row, revision history), and the plan (§2.9, §3.1, §3.3, §3.4, §6.2, §7.2, §8.3, §8.3a, §9.2, §14, §16). **No new IC** is introduced — IC-9 still bounds the barrier wait and its existing condition is preserved; no new `OutboxMessage` field, no schema change, no new dependency, no fourth public channel operation; **OD-1 and AM-1…AM-4 are unchanged**; **R13 single-instance / process-local is unchanged**; the **M3.2 ↔ P3-M4 boundary is unchanged**. New **Gate (Round 61)** recorded. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 61 (§57). |
| *(within 11)* | 2026-12-19 | **Round 62 corrections — *within rev. 11, no revision bump, no owner decision changed***: the Round 61 barrier wake-up **protocol** is corrected against **Tokio 1.54.2** (`Cargo.lock` pins it; the IC-5 verification step is discharged), recorded in **ADR-0005 rev. 5 §13**, **multiplayer.md rev. 11** (§6.4, §7.3d, §7.4 invariant row, revision history), and the plan (§2.10, §3.1, §3.3, §8.3a, §9.2, §14, §16). **R62-1 — the Tokio 1.54.2 `Notified` contract is corrected:** `Notified` is **`!Unpin`**, so `Notified::enable()` requires a `Pin<&mut Notified>`; `changed.notified()` **creates** the future and Tokio guarantees it receives every `notify_waiters()` call made **after creation**, even before the future is polled or enabled; `Notified::enable()` registers the future for **`notify_one()` only** and is **not required** for `notify_waiters()` wake-ups; a completed future is **fused** (later polls return `Ready` immediately) so it cannot be reused as a new wait; and there is **no `Notified::disable()`** — unregistration happens on **drop**. The Round 61 claim that a `Notified` future is "not registered until polled or enabled" and that "`disable()` unregisters it" is **withdrawn**. **R62-2 — the protocol is renamed "enable-before-read" → "create-before-read":** create and `tokio::pin!` a **fresh** `Notified` **before** the aggregate read on every iteration; `enable()` is retained only when the notification strategy also uses `notify_one()` and is **not required** for `notify_waiters()`; a **fresh future per iteration** (or an explicit documented reset of the pinned future) replaces polling a completed future again; the authoritative aggregate is **re-read after every wake-up**; and **no registry mutex or other lock is held across the create, the read, or the await**. A notification before the read is harmless (the read observes the terminal state and the iteration breaks without awaiting), a notification between the read and the await is received because the future was created before the read, and the next iteration cannot reuse a completed future because it is fused — **the no-lost-wakeup guarantee is not weakened**. **R62-3 — test-wording corrections and a new implementation-level test list:** the Round 61 R61-3 item (2) is rewritten from "notify before waiter registration" to "notification after future creation but before the aggregate read", and the plan §14 rows that said "registers via `enable()`" and "`disable()`" are rewritten; **ten planned-not-executed implementation-level tests** are added to plan §14 (notification after creation but before the read; after the read but before the await; multiple waiters awakened by one `notify_waiters()`; a wake-up followed by a second wait using a fresh future; a spurious/unrelated wake-up while the aggregate remains `Pending`; a terminal aggregate discovered on the next read without awaiting; cancellation while enabled or awaiting; no repeated polling of a completed future; no lock held across the await; no IC-9 timeout when the aggregate is terminal and the notification is delivered). **Preserved:** OD-1 and AM-1…AM-4; **R13 single-instance / process-local unchanged**; R59-3 shared pair aggregation; R60-1 `PairCompletionRegistry` ownership and monotone aggregation; R60-2 unbounded overlap; R61-1's race **conclusion**; R61-2 merge-if-present / drop-if-absent retirement; the lock order `L_game` → registry mutex → channel mutex; the **M3.2 ↔ P3-M4 boundary is unchanged**. **No new IC** is introduced — IC-9 still bounds the barrier wait and its existing condition is preserved; no new `OutboxMessage` field, no schema change, no new dependency, no fourth public channel operation. New **Gate (Round 62)** recorded. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 62 (§58). |
| *(within 11)* | 2026-12-19 | **Round 63 corrections — *within rev. 11, no revision bump, no owner decision changed***: the completion barrier's **wait condition** is reconciled with the Round 56 rule that `Failed` is **non-terminal and blocks the mark**, recorded in **ADR-0005 rev. 5 §13**, **multiplayer.md rev. 11** (§6.4, §7.3, §7.4, revision history), and the plan (§2.11, §3.1, §3.3, §6.2, §7.2, §8.3a, §10, §14, §16). **R63-1 — barrier wait predicate corrected:** descriptions that said the barrier "`await`s only while the aggregate is still `Pending`" imply that a barrier observing `Failed` **exits the loop**, abandoning the row **before an overlapping retry** could merge `Written` into the same entry. The wait condition is now **"any aggregate is non-terminal (`Pending` or `Failed`)"** — `N = {c ∈ E : A(c) ∈ {Pending, Failed}}` is non-empty (`N ≠ ∅`). Plan §7.2 now defines four mutually exclusive states: **(1) satisfied** — `E` empty or `N = ∅` ⇒ attempt the fenced mark; **(2) waiting on `Pending`** ⇒ do not mark, keep waiting, bounded by IC-9; **(3) waiting on `Failed`** — all of `N` are `Failed` ⇒ do not mark, **keep waiting**, bounded by IC-9, for an overlapping attempt's `record` to merge `Written`/`Disconnected` into the **same** entry via the lattice max, moving that connection from `N` to `T` and notifying `changed` so the barrier wakes, re-reads and re-decides; **(4) wait bound exceeded (IC-9)** ⇒ `resolve_all(Failed)` on queued handles, then abort the dispatch cycle **without marking** — the row stays undispatched and reclaimable, the next claim recomputes `E` from the delivered watermark alone, and **no `Failed` aggregate is treated as a successful terminal completion**. **R63-2 — one predicate, not two:** "every eligible recipient terminal (`Written`/`Disconnected`)" and "none has reported a retryable `Failed`" are the **same** condition under the lattice `Pending < Failed < Disconnected < Written` — `Failed` is non-terminal, so `N = ∅` already excludes it. The Round 56 two-clause phrasing is retained in place as historical text and annotated, not rewritten. **R63-3 — no `Failed → Pending` reset:** registration over an existing entry is a **no-op** (rule 1) — over `Failed` it leaves `Failed`, over a terminal outcome it preserves it — which is **distinct** from the `record` path (R61-2: merge-if-present, drop-if-absent); a retry never erases a prior outcome and a stale re-registration cannot mask a peer's `Written`. **R63-3 test matrix:** **ten planned-not-executed** barrier state-machine tests are added to plan §14 (the `Pending`→`Written` transition satisfies the barrier; `Pending`→`Failed` leaves it waiting; `Failed` persists while a same-row retry is in flight; existing `Failed` plus retry success merges to `Written`; existing `Failed` plus retry failure stays `Failed`; `Failed` with no successful overlapping attempt reaches IC-9 and aborts without marking; a stale worker's `Failed` cannot overwrite a peer's `Written`; one `Written` plus one `Failed` does not satisfy the barrier; a later `Disconnected` satisfies the terminal condition; and a successful terminal event is not overtaken by its snapshot per AM-1), each stating the **registry state**, **barrier result**, **mark result**, and **cleanup behavior**; one new interleaving sequence is added to plan §8.3a ("Barrier waits on a `Failed` aggregate for an overlapping retry"). **Preserved:** OD-1 and AM-1…AM-4; **R13 single-instance / process-local unchanged**; R59-3 shared pair aggregation; R60-1 `PairCompletionRegistry` ownership and monotone aggregation; R60-2 unbounded overlap; R61-1's race conclusion; R61-2 retirement; and the R62 **create-before-read** protocol — only its wait **predicate** changes. The lock order `L_game` → registry mutex → channel mutex is unchanged and no lock is held across the create, the read, or the await. **No new IC** is introduced: IC-9 still bounds the barrier wait, its existing condition is preserved, and it now governs **both** waiting states; no new `OutboxMessage` field, no schema change, no new dependency, and no fourth public channel operation. New **Gate (Round 63)** recorded. No code, dependencies, migrations, schemas, `.proto` files, or CI touched. **P3-M3.2 remains NOT AUTHORIZED** pending the owner's review and approval of the corrected contract and plan. Status remains Proposed. Round history: review-notes.md round 63 (§59). |
| *(within 11)* | 2026-12-20 | **Round 65 owner-approved amendment (OD-12) — *within rev. 11, no revision bump, no owner decision changed***: the owner approved one **new** decision, **OD-12**, amending the game lifecycle/result invariant to `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`. `Finished` requires a result; `WaitingForPlayers`, `Ready`, and `Active` require `result IS NULL`; **archival is a post-finish transition that retains the original result** and never creates, clears, or changes one; the `result` enum (`white_win`, `black_win`, `draw`, `cancelled`) is unchanged. A SQL `CHECK` enforces the relationship and the application transition logic preserves it. **R65-1 — documentation reconciled in place, no revision bump:** `multiplayer.md` rev. 11 (§5.1 state table + new "Result lifecycle invariant" paragraph, §5.3, §7.3 DDL `CHECK` + comment, §7.4 invariant table, §7.7 corruption check, §7.8 archival retains result, §8.3 transaction-safety row, new **§14C**, §15 revision history, header status/Date); `decisions/0005-persistence.md` rev. 5 (§7 file-adapter corruption invariants, §8 enforcement model, §8 retention note, header status/Date, revision history); `overview.md` rev. 4 (§4 `LifecycleState`/`GameResult` rows, §8 persistence invariant, §8 retention, header status). **The implementation plan `plans/p3-m3.2-postgres-outbox.md` required no change** — it contains no lifecycle/result invariant statement. **R65-2 — delivered code already matches the amendment:** `d8d617c` ("P3-M3.2 — M1 Schema Review Correction") ships the corrected `CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS NOT NULL))` at `crates/game-server/migrations/0001_init.sql:18` plus four real-PostgreSQL tests in `crates/game-server/tests/schema.rs` (`games_finished_with_result_accepted`, `games_archived_with_result_accepted`, `games_archived_without_result_rejected`, `games_non_terminal_with_result_rejected`); `1b90092` shipped the preservation/audit work (`repository/fake.rs`, `repository/transition.rs`, `tests/pg_probe.rs`). Comment-only reconciliations were made in `crates/chess-models/src/record.rs` and `crates/chess-models/tests/serde.rs`. **Preserved:** OD-1, AM-1…AM-4, D-1…D-12, and the §14 decisions #1–#7 verbatim; **OD-2…OD-11 were never issued** and the gap is recorded here and in review-notes.md round 65 (§60) without retroactive filling; the 83-line migration is not rewritten and no second migration is added; no probe-schema cleanup; `crates/game-server/src/repository/transition.rs` unchanged (already rejects terminal states); no protocol/protobuf, dependency/manifest, or CI change; no new IC; the **M3.2 ↔ P3-M4 boundary is unchanged**. **No `Finished → Archived` transition is implemented**; M2 and M4–M9 remain unauthorized. New **Gate (Round 65)** recorded. **P3-M3.2 remains NOT AUTHORIZED** and is **not claimed complete**. Status remains Proposed. Round history: review-notes.md round 65 (§60). |
