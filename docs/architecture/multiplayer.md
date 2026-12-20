# Multiplayer Architecture — Consolidated Phase 2 Contract

> Status: **Proposed — rev. 11 (Round 55 P3-M3.2 outbox contract
> finalization; ADR-0005 rev. 5; **Round 56 corrections within rev. 11** —
> completion barrier, per-connection ordering, delivered watermark,
> delivery contract, outbox-is-not-an-event-log; **Round 57 corrections
> within rev. 11** — channel drain interface and watermark-only eligibility;
> **Round 58 corrections within rev. 11** — retry ordering, disconnect vs
> writer termination, writer wake-up; **Round 59 corrections within rev. 11** —
> reclaim-overlap failure semantics: writer drain continuation after `Failed`,
> queued-vs-in-flight bound wording, per-`(row, connection)` outcome
> aggregation; **Round 60 corrections within rev. 11** — the aggregation rule
> gains a concrete shared mechanism (a process-local
> `PairCompletionRegistry`; a durable variant evaluated and rejected), and the
> reclaim-overlap bound is corrected to **no finite maximum** with
> bound-independent correctness; **Round 61 corrections within rev. 11** — two
> races in the Round 60 `PairCompletionRegistry` contract: the barrier
> **wake-up protocol** (R61-1 — `notify_waiters()` wakes only already-registered
> waiters and stores no permit otherwise, so a notify issued between a barrier's
> aggregate read and its wait is lost; the barrier must **enable its waiter
> before it reads** and re-read after every wake-up) and **entry retirement**
> (R61-2 — `record` is **merge-if-present, drop-if-absent**, registration is the
> sole creator of entries, so a late report over a retired key creates no
> orphan; each key is created at most once and removed at most once, which
> proves the registry is bounded by live pairs))**
> **Round 62 corrections within rev. 11** — the Round 61 barrier wake-up
> **protocol** is corrected against **Tokio 1.54.2** (`Cargo.lock` pins it; the
> IC-5 verification step is discharged): `Notified` is **`!Unpin`** and
> `Notified::enable()` requires a `Pin<&mut Notified>`; `changed.notified()`
> **creates** the future, and Tokio guarantees it receives every
> `notify_waiters()` call made **after creation** even before the future is
> polled or enabled; `enable()` registers the future for **`notify_one()` only**
> and is **not required** for `notify_waiters()` wake-ups; a completed future is
> **fused** (later polls return `Ready`) so it cannot be reused as a new wait;
> and there is **no `Notified::disable()`** — unregistration happens on **drop**.
> The protocol is therefore renamed **"create-before-read"** (R62-2): create and
> `tokio::pin!` a **fresh** `Notified` **before** the aggregate read on every
> iteration, `enable()` it only when the notification strategy also uses
> `notify_one()`, **re-read the authoritative aggregate after every wake-up**, and
> hold **no lock across the create, the read, or the await**. The Round 61
> race **conclusion** (a notify between the read and the wait is lost), R61-2,
> the no-lost-wakeup guarantee, and the IC-9 bound are **unchanged**; **no new
> IC** and no owner decision changed**
> **Round 63 corrections within rev. 11** — the completion barrier's
> **wait condition** is reconciled with the Round 56 rule that `Failed` is
> **non-terminal**. The barrier waits while **any aggregate is non-terminal
> (`Pending` or `Failed`)** — `N ≠ ∅` — **not** "while the aggregate is still
> `Pending`". A `Failed` aggregate therefore does **not** end the wait: the
> barrier stays in **state 3 (waiting on `Failed`)** and keeps waiting, bounded
> by IC-9, for an **overlapping retry** to merge `Written`/`Disconnected` into
> the **same** entry via the lattice max, which notifies `changed` and moves
> that connection into the terminal set. The four states (satisfied / waiting on
> `Pending` / waiting on `Failed` / wait bound exceeded) and their transitions
> are defined normatively in `plans/p3-m3.2-postgres-outbox.md` §7.2. The mark
> predicate is collapsed to a **single** condition — `N = ∅` (R63-2): "every
> recipient terminal" and "none is `Failed`" are the same test under the lattice
> `Pending < Failed < Disconnected < Written`. Registration over an existing
> `Failed` entry is a **no-op** — never reset to `Pending` (R63-3), distinct from
> the `record` path (R61-2: merge-if-present, drop-if-absent). On IC-9 expiry the
> worker aborts **without marking** and the row stays undispatched and
> reclaimable; **no `Failed` aggregate is treated as a successful terminal
> completion**. The outcome lattice, R59-3 aggregation, R60-1 ownership, R60-2,
> R61-1/R61-2, and the R62 **create-before-read** protocol are **unchanged** —
> only the predicate that decides when the barrier stops waiting is corrected.
> **No new IC** (IC-9 already bounds the wait and governs both waiting states)
> and no owner decision changed**
> **Round 65 owner-approved amendment within rev. 11 (OD-12)** — the
> lifecycle/result invariant is **amended**: a game holds a non-`NULL` result
> **exactly when** its lifecycle is `Finished` **or** `Archived`
> (`lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`). `Finished`
> requires a result; the non-terminal states (`WaitingForPlayers`, `Ready`,
> `Active`) require `result IS NULL`; **archival is a post-finish transition
> that retains the original result** — it never creates, clears, or changes a
> result. The `result` enum is unchanged (`white_win`, `black_win`, `draw`,
> `cancelled`). The SQL `CHECK` constraint (§7.3) enforces the relationship and
> the application transition logic preserves it (§7.4, §7.7, §7.8, §8.3); see
> §5.1, §5.3 and **§14C**. **No `Finished → Archived` transition is implemented**
> here; archival remains deferred (§7.8). Recorded **within rev. 11 with no
> revision bump**; **OD-1, AM-1…AM-4, D-1…D-12 and §14 decisions #1–#7 are
> preserved verbatim**. **Documentation and constraint reconciliation only —
> P3-M3.2 remains unauthorized and is not claimed complete.**
> (awaiting owner approval
> of the architecture as a whole; the seven §14 owner decisions were
> **approved 2026-12-14**; ADR-0003 rev. 3, ADR-0006 rev. 4, ADR-0009 rev. 2,
> ADR-0005 rev. 3, and §14A D-1…D-10 were **approved 2026-12-15**; ADR-0005
> rev. 4 §11/§12 and §14A D-11 were **approved 2026-12-16** (Round 49);
> §14A **D-12** (transactional outbox notification intent) and the §14B
> amendments **AM-1…AM-4** were **approved 2026-12-19** (Round 55); **no
> implementation authorized by this document**)
> Date: 2026-12-13 (rev. 4: 2026-12-14; rev. 5: 2026-12-14; rev. 6: 2026-12-14; rev. 7: 2026-12-15; rev. 8: 2026-12-15; rev. 9: 2026-12-15; rev. 10: 2026-12-16; rev. 11: 2026-12-19; Stage 2.9 amendments within rev. 8: 2026-12-15; Round 45 status amendments within rev. 9: 2026-12-15; Round 50 reconciliation within rev. 10: 2026-12-16; Round 55 outbox decisions within rev. 11: 2026-12-19; **Round 56 corrections within rev. 11: 2026-12-19; Round 57 corrections within rev. 11: 2026-12-19; Round 58 corrections within rev. 11: 2026-12-19; Round 59 corrections within rev. 11: 2026-12-19; Round 60 corrections within rev. 11: 2026-12-19; Round 61 corrections within rev. 11: 2026-12-19; Round 62 corrections within rev. 11: 2026-12-19; Round 63 corrections within rev. 11: 2026-12-19; **Round 65 owner-approved amendment (OD-12) within rev. 11: 2026-12-20**)
> Companions: [overview.md](overview.md),
> [implementation-roadmap.md](implementation-roadmap.md),
> [decisions/0003-crate-layout.md](decisions/0003-crate-layout.md),
> [decisions/0005-persistence.md](decisions/0005-persistence.md),
> [decisions/0006-protocol-and-auth.md](decisions/0006-protocol-and-auth.md),
> [decisions/0009-auth-abstraction.md](decisions/0009-auth-abstraction.md)

This document is the **single authoritative contract** for server-authoritative
multiplayer (Phase 2 / roadmap P3–P4). It consolidates and supersedes the
rev. 2 protocol, persistence, clock, and synchronization designs; the round
  history lives in [review-notes.md](review-notes.md) (rounds 3–25) and is not
reproduced here. Where rev. 2 and this document disagree, **this document
wins**; rev. 2 text that survived the consolidation is noted in §15.

Rev. 5 is a **documentation-only reconciliation** (Stage 2.5): it corrects
authority and revision references, proposes resolutions for the outstanding
protocol design gaps (cancellation command, command acknowledgements, game
events, deferred domain types, protocol-version negotiation) in a new §14A
of *proposed* owner decisions, and bounds the P3-M2 invitation-token scope
in §9.6. It adds **no implementation**; the `.proto` definitions, generated
code, and crate sources are untouched — the proposed additions (§4.2–§4.3)
are contract text awaiting owner approval and the P3-M2 milestone that lands
them.

Rev. 6 is a **documentation-only protocol-contract consistency review**
(Stage 2.6): it unifies the `CommandAck` contract (one ack per accepted
command, every ack carrying `command_id` + authoritative `version`; §4.2–
§4.4), moves `game_id` and `version` into the outer `GameEvent` envelope
(§4.2, §6), specifies the **bearer** invitation-redemption model and the
token **hashing contract** (§9.6), and pins the first-frame protocol-
version validation sequence (§4.5). §14A proposals D-2/D-4/D-5 are updated
**  in place** and remain *proposed*; no `.proto` file, generated type,
manifest, or application source changes.

Rev. 7 is a **documentation-only state-transition consistency review**
(Stage 2.7): it specifies the **CreateGame idempotency path** — a separate
 `create_requests` record keyed by `(player_id, command_id)` plus an
encrypted invitation-token recovery column, §7.3/§8.8 — so creation retries
replay the original ack (including the token) before *and* after a restart
*(Stage 2.8: the rev. 7 "byte-for-byte" wording is replaced by the precise
**semantic replay** contract — §8.8)*; fixes the **draw-decline transition** (decline clears the
pending offer and increments the version by exactly 1, §5.5/§6.1); pins
**terminal move outcome delivery** (the authoritative `Snapshot` at the
terminal `MoveApplied`'s version is the sole source of `result`, §4.4/§6.2/
§6.4); reconciles the §9.6 **rev. 5 bearer-wording residue** with the rev. 6
bearer model; corrects the **domain-separation wording** (cross-domain
confusion prevention — collision resistance remains a SHA-256 property);
amends §14A **D-5 in place** (recovery-only encrypted column); and fixes
stale `§8.2 step` cross-references. §14A proposals keep their *proposed*
status; no `.proto` file, generated type, manifest, or application source
changes.

Rev. 8 is a **documentation-only cryptography and idempotency-contract
finalization** (Stage 2.8): it specifies the complete **AES-256-GCM
encryption envelope** for `games.invitation_token_encrypted` (binary
layout, 96-bit CSPRNG nonce, 128-bit tag, AAD binding the ciphertext to
`game_id` + creator `player_id` + `command_id`, key-version byte) and the
**key lifecycle** rules (§8.8); pins the **digest representation** —
`invitation_token_hash` is PostgreSQL `BYTEA` holding exactly 32 digest
bytes, with the raw-token verification procedure stated explicitly
(§7.3/§9.6); and replaces the rev. 7 "byte-for-byte" ack-replay wording
with the precise **semantic replay** contract — identical `command_id`,
creation `version`, `game_id`, and original `invitation_token` *value*,
with the outer `request_id` reflecting the current request (§4.2/§4.4/
§8.8). No `.proto` file, generated type, manifest, or application source
changes; §14A proposals and ADR-0009 keep their existing statuses.

Stage 2.9 applies corrections **within rev. 8** (documentation only): the
**AAD creator-identity reconstruction** is pinned to the matched
`create_requests` row's authenticated `player_id` with fail-closed
consistency checks (§8.8 — `game_players` carries no creator marker, so
the creator seat alone cannot identify the creator once both seats are
occupied); the **encrypted-token retention** is coordinated with the
`create_requests` idempotency record and the semantic-replay guarantee
(§7.3/§7.8/§8.8 — the ciphertext is not nulled while replay is promised,
and redemption validity is kept distinct from recovery retention); and
stale live revision references and `BYTEA(32)` notation are corrected
across the architecture documents. No `.proto` file, generated type,
manifest, or application source changes.

Rev. 9 is a **documentation-only P3-M3 persistence design finalization**
(Stage 3.0): it resolves the design-review blockers B1–B6 by pinning the
persistence details the contract left open for P3-M3 — the **durable ack
representation** (versioned JSON `game_commands.ack_payload`; `GameCreated`
never stored; accepted no-ops record the unchanged version — D-6), the
**rejected-command policy** (`outcome`/`error_code` removed; recorded rows
are accepted/processed commands, P3-M2 parity — D-7), **file-adapter
CreateGame idempotency** (a `create_requests` index at
`<data>/create_requests/<player_id>/<command_id>.json`, ordered writes,
orphan quarantine, no multi-file atomicity assumption — D-8), **repository
transaction ownership** (`commit_transition` owns the full §8.2 sequence;
`record_command_result` removed; `list_open_games`/`GameSummary` deferred to
P4 — D-9), and **raw payload-hash storage** (`BYTEA NOT NULL CHECK
(octet_length(...) = 32)` in both `game_commands` and `create_requests`;
file adapter stores lowercase hex;
the canonicalization is unchanged — D-10). ADR-0005 is revised to rev. 3
(Proposed at design time; **Approved 2026-12-15**, round 45) to conform. The
§9.6/§8.8 **invitation-token contract is
preserved verbatim** — no architecture-level change to the approved token-
recovery design is proposed. Dependency selection (SQL driver, async trait,
AES-GCM crate, CI PostgreSQL provisioning) is an **implementation choice**
for the authorized P3-M3 milestones, not an owner decision. No `.proto`
file, generated type, manifest, or application source changes.

Sections: §1 scope & authority · §2 crate boundaries · §3 topology · §4
protocol · §5 lifecycle & application behavior · §6 sync · §7 persistence ·
§8 transactions & idempotency · §9 auth · §10 errors · §11 deployment ·
§12 testing · §13 exclusions · §14 owner decisions (approved 2026-12-14) ·
§14A owner decisions (Stage 2.5 — D-1/D-2/D-4/D-5 approved 2026-12-15;
D-3 approved 2026-12-15; Stage 3.0 — D-6…D-10 approved 2026-12-15) ·
§15 revision history.

---

## 1. Scope, authority, and superseded statements

### 1.1 Authority map

| Topic | Authoritative document |
|---|---|
| Crate layout & dependency rules | ADR-0003 rev. 3 + this doc §2 |
| Wire protocol, versioning, tooling | ADR-0006 rev. 4 + this doc §4 |
| AuthN/AuthZ abstraction | ADR-0009 rev. 2 + this doc §9 |
| Game lifecycle, draw-offer policy, application outcomes | this doc §5 |
| Snapshot/event synchronization | this doc §6 |
| Persistence schema, invariants, retention | **this doc §7–§8 (authoritative)**; ADR-0005 rev. 5 conforms (**Approved 2026-12-15 rev. 3; rev. 4 §11/§12 approved 2026-12-16; rev. 5 §13 approved 2026-12-19** — it defers to this document where they differ) |
| Transaction sequence, concurrency, idempotency | this doc §8 |
| Error taxonomy | this doc §10 |
| Milestone sequencing & owner gates | implementation-roadmap.md rev. 11 (Round 55: M3.2 re-scoped; reference updated from rev. 10) |
| Chess rules (legality, draws, reconstruction) | `chess-core` (ADR-0002) — never re-implemented here |

### 1.2 Statements superseded by this revision

| Rev. 2 location | Superseded by | Reason |
|---|---|---|
| §4.1 ticket/cookie auth detail | §9 + ADR-0009 | Auth moved behind a `SessionVerifier` abstraction; real provider deferred (owner decision) |
| §4.3 spectator coexistence, `replaced` events | §5.2, §6.4 | No spectators in the initial release; multi-device per player via one subscription |
| §5.1 JSON envelope, `hello`/`welcome`/`cmd`/`ack` types | §4 | Binary Protobuf frames with `ClientMessage`/`ServerMessage` oneofs |
| §5.2 three-version scheme (`server_seq` / `pos_version` / `game_version`) | §6.1 | One monotonic **game version** per game; all sync anchored on it |
| §5.7 draw-claim outcomes A–D, FIDE §9.5.3 +120 s penalty ledger, deferred `clock_penalty_applied` catch-up | §5.6, §13 | Clocks excluded from the initial release; the penalty ledger required clocks and is dropped with them. Claim evaluation (granted/inadmissible) and automatic draws are retained |
| §6 clocks (tick loop, flag fall, pause, recovery clamp, penalty application) | §13 | Clocks excluded from the initial release |
| §7 append-only event log (`events.jsonl`, `record.json`, operation envelopes, CRC framing, per-game writer mutex, lazy per-game loads, crash-class table) | §7, §8 | Relational schema (`games` / `game_players` / `game_moves` / `game_commands`) committed transactionally; durability boundary is the DB commit, not a log fsync |
| §9 Redis scaling role (ownership, presence, relay) | §11 | No Redis; single-instance deployment; distribution seams documented, not built |
| ADR-0005 rev. 1 layout (`users/`, `sessions/`, `games/<id>/events.jsonl`, `matchmaker-redis` feature) | ADR-0005 rev. 2 | Same reasons |
| ADR-0006 rev. 2 JSON transport ("revisit binary only on measured load") | ADR-0006 rev. 3 | Protobuf mandated for Phase 2 |

### 1.3 What this document does **not** do

It does not authorize implementation, does not mark the architecture
approved, and does not start any milestone. Approval status is recorded in
[review-notes.md](review-notes.md) round 12; the seven §14 owner decisions
were approved 2026-12-14 (round 19) — recording them does not approve this
document or any ADR as a whole. Rev. 5 adds a §14A of **proposed** owner
decisions (protocol-gap resolutions and the P3-M2 token scope); those remain
proposals until the owner approves them. Rev. 6 (Stage 2.6) is a
protocol-contract consistency review: it unifies the `CommandAck` contract,
normalizes the `GameEvent` envelope, specifies the bearer invitation-
redemption model and the token hashing contract, and pins the first-frame
version-check sequence — the §14A D-2/D-4/D-5 proposals are updated **in
place** and stay proposals until the owner approves them. Rev. 7 (Stage
2.7) adds the CreateGame idempotency path (§7.3/§8.8), the draw-decline
transition, terminal move outcome delivery, the §9.6 bearer-wording
reconciliation and the domain-separation wording correction — the §14A
D-5 proposal is updated **in place** and stays proposed until the owner
approves it.

**Status update (2026-12-15, Stage 3.0):** §14A D-1, D-2, D-4, and D-5 were
owner-approved (ref `0a3ddab`); D-3 remains **proposed**. Stage 3.0 added
D-6…D-10, all **proposed**. The historical rev. 5–7 notes above record the
status at the time they were written and do not contradict this update.

**Status update (2026-12-15, Round 45):** §14A **D-3** and **D-6…D-10** were
owner-approved 2026-12-15, together with **ADR-0005 rev. 3** (documentation
only). All §14A decisions D-1…D-10 are now approved; the overall document
architecture remains **Proposed** pending separate owner approval, and no
implementation is authorized by these approvals (the roadmap P3-M3 gate
still applies). The historical notes above record the status at the time
they were written.

**Status update (2026-12-16, Round 49 / rev. 10):** two P3-M3
persistence-contract amendments were owner-approved, recorded in **ADR-0005
rev. 4 §11/§12** and this document (Decision A — repository-generated
`GameId` + recoverable `CreateGame` result, §7.2/§8.8/§9.6, §14A D-3/D-5/D-9
amended in place; Decision B — durable pending draw-offer state, §5.5 rule 10
/§6.2/§7.3–§7.7/§8.2, new §14A **D-11**). The cryptographic contract, the
D-6…D-10 persistence contract, and all lifecycle/draw-offer version semantics
are unchanged. The overall document architecture remains **Proposed** pending
separate owner approval, and **no implementation is authorized** — the roadmap
**P3-M3.1b** entry is the implementation gate. The historical notes above
record the status at the time they were written.

---

## 2. Crate boundaries and dependency graph

Four crates participate in Phase 2. `chess-core` already exists (Phase 1);
`chess-models`, `chess-protocol`, and `game-server` are **new**.

| Crate | Responsibility | Internal deps | External deps (allowed) | Explicitly forbidden |
|---|---|---|---|---|
| `chess-core` | Pure chess rules: legal moves, check/mate/stalemate, castling, en passant, promotion, FEN, draw evaluation (threefold/fivefold/75-move/dead position), `RepetitionKey`, `ChessGame` aggregate, deterministic reconstruction from FEN + move list | none | (existing Phase 1 set) | Dioxus, Axum, Postgres, Redis, Protobuf, any I/O |
| `chess-models` | Application-domain models shared across the stack: `GameId`, `PlayerId`, lifecycle states, seat/color, draw-offer state, `InvitationToken` (single-use game-join secret, §9.6 — a pure application-domain type, not a transport credential and not a chess-core type) | none | serde, uuid | **chess-core** (no `ChessGame`/`Position`/FEN types here), chess rules, DB or transport types |
| `chess-protocol` | `.proto` definitions, prost-generated types, `ClientMessage`/`ServerMessage` envelopes, protocol version types | none | prost, serde | chess rules, DB types, Dioxus |
| `game-server` | Orchestration: chess-core integration, model↔core↔protocol conversions, command processing, lifecycle/draw-offer application state, persistence abstraction + adapters, WebSocket transport, snapshot sync, `security` module (auth abstraction) | chess-core, chess-models, chess-protocol | axum, tokio, sqlx (PG), serde, uuid, prost consumers | Nothing beyond its remit; **all FEN/UCI/SAN conversions live here** |

> **Type placements (D-3 — approved 2026-12-15):** `GameRecord`
> (persistence read-model DTO, first consumer **P3-M3**) and `GameSummary`
> (lobby DTO, first consumer **P4**) in `chess-models`, and `ConnectionId`
> (transport/session concern, first consumer **P4**) in `game-server`, are
> **owner-approved under §14A D-3 (2026-12-15)**. They are
> deliberately not listed as established crate responsibilities above; no
> such type exists in source yet. See §7.2 and §14A D-3.

**Dependency rules (normative):**

1. `chess-models` **must not** depend on `chess-core`. This reverses the
   rev. 1/ADR-0003-original direction and is the single most important
   boundary: domain models stay transport- and engine-agnostic.
2. `chess-protocol` is pure wire format. It knows no domain logic and no
   engine types.
3. `game-server` is the **only** crate that converts between
   `chess-models` ↔ `chess-core` ↔ `chess-protocol`. FEN parsing, UCI
   validation/translation, and SAN derivation happen exclusively here.
4. No cycles. `chess-core`, `chess-models`, `chess-protocol` are leaves.
5. `packages/ui` (client) may depend on `chess-core` (board rendering,
   optimistic validation), `chess-models`, and `chess-protocol` (wire
   types), but **never** on `game-server`. `packages/api` depends on
   `chess-models` + `chess-protocol`, and on `game-server` only under the
   `server` feature (ADR-0003 wiring).

```mermaid
graph TD
    CC[chess-core] --> GS[game-server]
    CM[chess-models] --> GS
    CP[chess-protocol] --> GS
    CP --> UI[packages/ui]
    CM --> UI
    CC --> UI
    CP --> API[packages/api]
    CM --> API
    GS --> API
    CM -. must NOT depend .- CC
```

(Dashed edge = forbidden direction, drawn for clarity only.)

---

## 3. Server topology and application state

- **One server process** (ADR-0001): the existing Axum entrypoint in
  `packages/api` hosts Dioxus SSR/server functions, the custom router, and
  `game-server`. **No separate server process is introduced.**
- **One `GET /ws/game` WebSocket route** (axum 0.8 `extract::ws`; axum
  re-exports tungstenite, so `game-server` needs no direct
  `tokio-tungstenite` dependency for serving — a client-side tungstenite dep
  may appear only as a *dev*-dependency for integration tests).
- `AppState` (overview.md §5) holds: the `GameRegistry`, repository
  implementations (PG or file), the `SessionVerifier` (§9), and config. Both
  entry paths share **one** `Arc<AppState>`; no path constructs its own
  registry.
- **Game state model:** each active game has an in-memory session owning a
  `chess_core::ChessGame` aggregate plus application state (lifecycle,
  seats, draw offer). In-memory state advances **only after** a durable
  commit (§8.2 step 12). The registry is the fan-out root (§6.4).
- **Server functions** (Dioxus fullstack) remain for non-real-time
  operations: profiles, lobby/open-game listing, WS ticket issuance when a
  WebView cannot carry cookies (§9.2). Game-lifecycle operations
  (create/join/start/move/…) travel over the WebSocket (§4.3).
- No HTTP polling for game updates (root AGENTS.md rule).

---

## 4. Protocol contract (Protobuf over WebSocket)

### 4.1 Transport and subprotocol

- Frames are **binary Protobuf** messages. The WebSocket subprotocol is
  **`chess.v1.protobuf`**, negotiated during the HTTP upgrade. A client that
  does not offer it is rejected at upgrade (HTTP 401/400) before any frame
  exists.
- **Both** the subprotocol and an in-band envelope version are validated
  (§4.7 explains why both).
- One frame = one `ClientMessage` (client→server) or one `ServerMessage`
  (server→client). No batching, no fragmentation at the application layer.

### 4.2 Envelopes

```text
ClientMessage {
  protocol_version: Version { major: u32, minor: u32 }
  request_id:       string        // client-generated (UUID); echoed on ack/error; empty on unsolicited server messages
  command:          oneof Command {
    CreateGame      { command_id, color: White | Black }  // color: creator's choice; White default (§4.3, §14 #4)
    JoinGame        { game_id, invitation_token, command_id, expected_version }  // invitation_token: bearer join secret (§9.6)
    StartGame       { game_id, command_id, expected_version }
    MakeMove        { game_id, command_id, expected_version, uci: string }
    ClaimDraw       { game_id, command_id, expected_version, rule: ThreefoldRepetition | FiftyMove }
    OfferDraw       { game_id, command_id, expected_version }
    CancelDrawOffer { game_id, command_id, expected_version }
    RespondDrawOffer{ game_id, command_id, expected_version, accept: bool }
    Resign          { game_id, command_id, expected_version }
    CancelGame      { game_id, command_id, expected_version }  // §14A D-1, approved 2026-12-15; landed at P3-M2 (ref 0a3ddab)
    RequestSync     { game_id, since_version: u64 }   // 0 = full snapshot
    Ping            { }
  }
}

ServerMessage {
  protocol_version: Version { major: u32, minor: u32 }
  request_id:       string        // correlation; empty on unsolicited messages
  message:          oneof Message {
    ConnectionReady { connection_id, player_id, server_time }
    CommandAck      { ... }        // exactly one per accepted command (§4.4 ack table)
    GameEvent       { game_id, version: u64, event: oneof Event { ... } }  // §4.4 event table
    Snapshot        { ... }        // §6.2 contents
    Error           { code, subcode, message, classification, current_version? }  // §10
    Pong            { }
  }
}
```

Rules:

- **Every mutating command** carries `command_id` (UUID, client-generated,
  unique per player per game) and `expected_version`. `CreateGame` carries
  `command_id` but no `expected_version` — creation is the sole exception
  because no game exists yet; its ack reports `version = 0` (the creation
  version, §6.1). `CreateGame` follows a **separate idempotency path**
  (§8.8 — a `create_requests` record keyed by `(player_id, command_id)`),
  not the per-game `game_commands` key, because no `game_id` exists when
  the command is first received.
- `CreateGame` accepts the creator's `color` (White | Black; **White
  default** — owner-approved decision #4, §14). Its `CommandAck::GameCreated`
  returns the new `game_id` **and** the single-use `invitation_token` (§9.6) —
  delivered exactly once to the creator, never included in snapshots,
  `GameEvent`s, or logs. The ack is **semantically replayable** on
  same-payload retry (including after a server restart) via the §8.8
  recovery path — the server reconstructs the ack from durable state
  without re-issuing a token: identical `command_id`, `version = 0`,
  `game_id`, and `invitation_token` *value*; the outer `request_id`
  reflects the current request (§8.8, Stage 2.8).
- `JoinGame` requires a valid bearer `invitation_token` for the target
  `game_id`; invalid, consumed, or wrong-game tokens all fail identically with
  `NOT_AUTHORIZED` / `invalid_invitation` (§9.6, §10). The `game_id` alone is
  **not** a join secret.
- `RequestSync` and `Ping` are non-mutating: no `command_id`, no
  `expected_version`, and they never produce a `CommandAck` (§4.4).
- Moves are **UCI strings** (e.g. `e2e4`, `e7e8q`). The server validates and
  translates via chess-core (§2 rule 3); clients never submit board state,
  only the move intent.
- **Exactly one `CommandAck` per accepted command**, sent to the issuing
  connection (fire-and-forget is not used). A command that is *rejected*
  produces no ack — it produces an `Error` (§10 classification) — and a
  same-payload `command_id` replay returns the **stored ack** (§8.2 steps 2,
  5). Every ack carries the `command_id` it answers and the authoritative
  post-command `version` (§4.4).
- Unknown `oneof` variants client→server: `INVALID_COMMAND`, connection
  stays up (forward compatibility). Unknown variants server→client: client
  logs and skips.

### 4.3 Operation surface

| Operation | Mutating? | Requires seat? | Notes |
|---|---|---|---|
| `CreateGame` | yes (new game) | creator | Creator chooses color (White/Black, **White default** — owner-approved decision #4, §14); ack carries `game_id` + single-use `invitation_token` (§9.6); game → `WaitingForPlayers`. Idempotency: separate `create_requests` key (§8.8), replay returns a semantically identical ack (§8.8, Stage 2.8) |
| `JoinGame` | yes | joiner must be unseated | Requires valid `invitation_token` (§9.6; invalid/consumed ⇒ `NOT_AUTHORIZED`/`invalid_invitation`). Fills remaining seat; 2 seats → `Ready`; full/taken → `GAME_FULL` / `SEAT_TAKEN` |
| `StartGame` | yes | both seated | `Ready` → `Active`; either seated player may start |
| `MakeMove` | yes | mover's color to move | UCI; legality via chess-core; may end the game |
| `ClaimDraw` | yes (if granted) | player to move | Threefold/fifty-move; evaluated by chess-core (§5.6) |
| `OfferDraw` | yes | either seated player | Creates pending offer (§5.5) |
| `CancelDrawOffer` | yes | offeror only | Cancels own pending offer |
| `RespondDrawOffer` | yes | opponent only | Accept → draw (§5.5); decline → clears the pending offer, `version` +1 (Stage 2.7; §5.5 rule 9) |
| `Resign` | yes | either seated player | Opponent wins; clears pending offer |
| `CancelGame` | yes | either seated player | Game → `Finished(cancelled)`, `version` +1, `GameCancelled` event; valid only in `WaitingForPlayers`/`Ready` (§5.1; §14A D-1, approved 2026-12-15 — landed at P3-M2) |
| `RequestSync` | no | membership required | Snapshot at current version (§6) |
| `Ping` | no | no | Keepalive; server replies `Pong` |

Lobby/open-game listing and profiles are server functions, not WS commands
(§3). Discovery in the initial release is **private game creation +
invitation/joining** (share the single-use `invitation_token`, §9.6 — the
`game_id` alone is **not** a join secret); lobby listing is a convenience
extension.

**Ack table (normative — Stage 2.6):** every mutating command receives
**exactly one `CommandAck`** if accepted; a rejected command produces an
`Error` instead (§10). Each ack carries the answering `command_id` and the
authoritative `version` **after** the command's transition (§6.1); the
payload variant adds whatever the command's result needs and nothing more.

| Command | `CommandAck` variant | Payload beyond `command_id` + `version` |
|---|---|---|
| `CreateGame` | `GameCreated` | `game_id`, `invitation_token` (creator only, §9.6; `version = 0`; semantic replay via §8.8, Stage 2.8) |
| `JoinGame` | `CommandAccepted` | — |
| `StartGame` | `CommandAccepted` | — |
| `MakeMove` | `MoveAccepted` | `uci`, `san`, `fen` (§4.4) |
| `ClaimDraw` (granted) | `DrawClaimResult` | `granted = true`, `reason` (§5.6) |
| `ClaimDraw` (inadmissible) | `DrawClaimResult` | `granted = false`, `reason` — a processed command with a negative evaluation, **not** an error; `version` unchanged (§5.6) |
| `OfferDraw` | `CommandAccepted` | — |
| `CancelDrawOffer` | `CommandAccepted` | — |
| `RespondDrawOffer` (accept) | `CommandAccepted` | game → `Finished(draw)`; `version` +1 |
| `RespondDrawOffer` (decline) | `CommandAccepted` | offer cleared; `version` +1 — an accepted state-changing transition (§5.5 rule 9, §6.1) |
| `Resign` | `CommandAccepted` | `version` +1 |
| `CancelGame` (§14A D-1, approved) | `CommandAccepted` | `version` +1; game → `Finished(cancelled)` |
| `RequestSync` | *none* | answered by `Snapshot` (§6.2) |
| `Ping` | *none* | answered by `Pong` |

`CommandAccepted` is the generic variant (§14A D-2, approved 2026-12-15): no
per-command ack variant is introduced beyond the three existing payload
variants plus the generic one. Same-payload `command_id` replay ⇒ the stored
ack is replayed unchanged (§8.2 steps 2, 5).

### 4.4 Command acknowledgements, game events, and the move record

**Ack contract (normative — Stage 2.6):**

- **Exactly one `CommandAck` per accepted command**, delivered to the issuing
  connection. Rejection ⇒ `Error` (§10), never an ack.
- **Every ack identifies the command** it answers (`command_id`) — including
  idempotent replay, which returns a **semantically identical** ack: the
  same `command_id`, `version`, and payload values as the original;
  identical *serialized bytes* are **not** guaranteed (Protobuf
  serialization is not required to be byte-stable, and the outer
  `request_id` reflects the current request — §8.8, Stage 2.8). For
  ordinary per-game commands the stored result is reconstructed from
  `game_commands` (§8.2); for `CreateGame`, via the §8.8 `create_requests`
  recovery path.
- **Every ack exposes the authoritative resulting game version** (§6.1) — the
  post-transition version, so the issuing client can reconcile its optimistic
  view without a resync.
- Payload-carrying variants: `GameCreated` (creation result + join secret),
  `MoveAccepted` (move record, below), `DrawClaimResult` (granted/inadmissible
  evaluation). All others use the generic `CommandAccepted { command_id,
  version }` (§14A D-2, approved 2026-12-15).

**Event envelope (normative — Stage 2.6):** `GameEvent` carries its
identity in the **outer envelope**, not in the payload:

```text
GameEvent {
  game_id:   GameId   // the game this event belongs to
  version:   u64      // authoritative post-transition version (§6.1)
  event:     oneof Event { ... }  // payload variant
}
```

- `game_id` is **envelope-level**: every `GameEvent` belongs to exactly one
  game, and subscriptions are keyed by `(game_id, player_id)` (§5.2, §6.4),
  so the routing identity is a property of the envelope, not of each payload.
  Payload variants no longer carry their own `game_id`.
- `version` lives **only** in the outer envelope. A payload that also carried
  a version (the current `MoveApplied.version`) would allow the two to
  disagree; the envelope is the single source (§6.1: "one counter, one
  meaning, carried on every event, ack, and snapshot"). The reserved field
  number is not reused (§4.5 rule 1).
- Event payloads identify the **actor and the transition** (who did what),
  never routing or versioning.

**Event set** (current: `MoveApplied` plus the lifecycle/state variants
below — approved via §14A D-2 on 2026-12-15 and landed additively at P3-M2
(§4.5 rule 3); all variants below are part of the current event set):

| Variant | Actor fields | Published when |
|---|---|---|
| `MoveApplied` | `command_id`, `uci`, `san`, `fen` (§4.4 move record) | accepted move applied; for a **terminal** move the authoritative `result` is delivered by the `Snapshot` that immediately follows (§4.4 terminal-result delivery rule, Stage 2.7) |
| `GameCreated` | `creator_player_id`, `color` | creator takes the first seat |
| `GameJoined` | `player_id`, `color` | second seat filled; `WaitingForPlayers` → `Ready` |
| `GameStarted` | — | `Ready` → `Active` |
| `GameCancelled` | `cancelled_by` | D-1 cancellation accepted |
| `GameResigned` | `resigned_by`, `result` | resignation accepted |
| `DrawOffered` | `offerer_player_id` | offer created (§5.5) |
| `DrawOfferCancelled` | `offerer_player_id` | offeror cancels |
| `DrawOfferResponded` | `accepted` | response recorded (accept ⇒ `Finished(draw)`) |
| `DrawClaimGranted` | `rule` | claim evaluated granted (§5.6) |

`GameResultChanged` is deliberately **not** proposed: every terminal variant
above already carries (or implies) its outcome, and the authoritative
`result` is always readable from the snapshot at the event's `version`.
`GameCreated` as an event does not duplicate `CommandAck::GameCreated` — the
ack is the creator's private result (it carries the invitation token); the
event is the broadcast seat transition (it carries **no** invitation token).

**Terminal move result delivery (normative — Stage 2.7).** A move that ends
the game (checkmate, stalemate, automatic fivefold repetition, automatic
75-move rule, automatic dead position — §5.1, §5.6) commits exactly like any
other move: **one** version increment, **one** `MoveApplied` event. No
terminal-result field is added to `MoveApplied` or to the ack — the
authoritative result reaches subscribers via the **snapshot**:

- **Server ordering:** when a move's transaction commits with a terminal
  `result`, the server publishes the `MoveApplied` event **and then an
  authoritative `Snapshot` at the same `version` N** (the post-move version)
  to every subscription of that game (§6.3/§6.4). No extra version
  increment is issued for the snapshot; the snapshot is a read of the same
  committed state, not a second transition. For **non-terminal** moves no
  snapshot is pushed — the event alone carries the transition.
- **Client behavior:** after applying a `MoveApplied` whose envelope
  `version` is `last_applied + 1`, a client whose local chess-core evaluation
  says the game is terminal marks its result as *pending* and **must not
  finalize any result locally** (a local inference can disagree with the
  server — e.g. a claimed vs automatic draw distinction). The following
  `Snapshot` at that same `version` **is** the sole authoritative source of
  `result`; applying it finalizes the outcome. A client that misses the
  snapshot (disconnect, gap) resyncs per §6.2 and still converges on the
  authoritative result.
- **Rationale (rejected alternative):** adding an optional terminal `result`
  field to `MoveApplied` (or to `MoveAccepted`) would duplicate
  authoritative data already carried by the snapshot, creating a second
  place for the result to be defined and a wire change for a delivery
  concern; the snapshot-push form keeps the event contract and the `.proto`
  untouched (no 1.0 → 1.1 field additions beyond D-2) and keeps one
  authoritative source.

**Move record.** The authoritative record of an accepted move, carried by
both the `CommandAck::MoveAccepted` (to the issuer) and the
`GameEvent::MoveApplied` payload (to subscribers):

```text
MoveAccepted / MoveApplied {
  command_id: uuid     // echoes the client's idempotency key
  uci:        string   // as validated by the server
  san:        string   // derived by the server via chess-core (display only)
  fen:        string   // resulting authoritative position
}
```

The ack additionally carries `version` (§4.4 ack contract); on the event,
`version` is the **envelope's** version (same number — the event's envelope
version *is* the post-move version). `MoveApplied` keeps its `command_id`
field: an event may be observed by a subscriber that never issued the
command, so the ack correlation travels with the event.

SAN is **display data**; the durable authoritative move record is UCI (§7.5).

**Envelope normalization landed at P3-M2** (completed 2026-12-15) with the
1.0 → 1.1 minor bump (§14A D-2, approved): `game-server` was new in P3-M2,
no deployed client or server existed, and the `MoveApplied.version` field
number is reserved rather than reused (§4.5 rule 1).

### 4.5 Versioning and compatibility rules (normative)

1. **Never reuse** a Protobuf field number or oneof variant number, even
   after removing a field. Removed numbers/names are **reserved** in the
   `.proto` source.
2. **Never change** the meaning or wire type of an existing field/variant.
3. Prefer **new optional fields** or **new oneof variants** over changing
   existing ones. Additive changes bump `minor`; semantic changes require a
   new `major` (new subprotocol name, e.g. `chess.v2.protobuf`).
4. **Major-version mismatch** ⇒ server responds `Error(PROTOCOL_VERSION_
   UNSUPPORTED)` and closes the connection. Minor-version skew is tolerated
   (additive fields ignored by the older side).
5. Unknown fields are ignored on both directions (Protobuf default).
6. **First-frame sequence (normative — Stage 2.6, §14A D-4):** the
   connection opens as: upgrade (subprotocol + ticket authentication, §9.2 —
   the principal is already resolved before any frame exists) → the server
   queues `ConnectionReady` as the **first `ServerMessage`** → the client's
   first frame is a `ClientMessage` carrying `protocol_version`. The server
   validates the envelope version **after upgrade-time authentication and
   before any command processing**, in this order:
   1. **Undecodable first frame** (not valid `ClientMessage` bytes) ⇒ close
      the connection; no `Error` is sent (the frame carries no `request_id`
      to correlate, and a malformed frame must not be trusted enough to
      generate one).
   2. **Absent `protocol_version`** ⇒ treated as major 0 ⇒ mismatch (rule
      below).
   3. **Major mismatch** ⇒ `Error(PROTOCOL_VERSION_UNSUPPORTED,
      major_mismatch)` + close. No command is processed; the connection is
      terminal (§10).
   4. **Major match + minor mismatch** ⇒ **accepted**; the server processes
      the minor features it knows and logs the skew informationally. No
      separate negotiation round-trip exists — the version fields ride on
      every frame.
   5. **Decodable, version-valid frame** ⇒ normal processing begins (§4.2
      rules; §8.2 pipeline).
7. **Pre-`ConnectionReady` application frames:** a client may send an
   application command before it has read `ConnectionReady` (e.g. a fast
   client that pipelines its first command with its upgrade response). The
   frame is validated and processed normally — upgrade-time authentication
   already established the principal, so no unvalidated command can execute
   before compatibility is checked — and `ConnectionReady` still precedes the
   command's ack on the wire. The **client contract** nonetheless forbids
   this: a client waits for `ConnectionReady` before sending anything (§6.6).

### 4.6 Protobuf tooling decision

- `.proto` files live in `chess-protocol/proto/`; code generation uses
  **`prost-build`** in a `build.rs`.
- **`protoc` is required** in the developer environment and in CI. It is
  **not vendored** (no `protoc` binary committed; no `protoc-bin-vendored`
  dependency).
- The **required protoc version is pinned in the P3-M1 build documentation**
  — owner-approved decision #2 (§14): at P3-M1 start, pin the **latest
  stable `protoc`** available and record the exact version in the build doc;
  CI runs a dedicated protobuf-check job that fails if the generated code is
  stale or `protoc` is missing/wrong-version.
- Generated types are committed to the repo so consumers without `protoc`
  can still build against checked-in code (CI regenerates and diffs to
  enforce).

### 4.7 Why both subprotocol and in-band version

The subprotocol name is validated **once at upgrade** — it gives a clean,
pre-frame rejection and lets proxies/logs route on it. The envelope
`protocol_version` is validated **per frame** — it protects long-lived
connections against version skew, survives proxies that strip or rewrite the
subprotocol header, and is the authoritative check for frame acceptance.
The envelope version wins on conflict; the subprotocol is the fast-path
handshake.

---

## 5. Game lifecycle and application behavior

### 5.1 Lifecycle states and transitions

```mermaid
stateDiagram-v2
    [*] --> WaitingForPlayers: CreateGame
    WaitingForPlayers --> Ready: second seat filled
    WaitingForPlayers --> Finished: Cancelled (creator cancels)
    Ready --> Active: StartGame
    Ready --> Finished: Cancelled (either player cancels)
    Active --> Active: MakeMove / offers / claims (non-terminal)
    Active --> Finished: checkmate / stalemate* / automatic draw / granted claim / agreed draw / resignation
    Finished --> Archived: archival (operational; deferred)
    Archived --> [*]
```

\* stalemate and checkmate are detected by chess-core when a move is applied;
`Finished` carries the result chess-core produces.

**Result lifecycle invariant (OD-12 — owner-approved 2026-12-20, §14C):** a
game has a non-`NULL` result **exactly when** its lifecycle is `Finished`
**or** `Archived` — `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT
NULL`. `Finished` requires a result; the non-terminal states
(`WaitingForPlayers`, `Ready`, `Active`) require `result IS NULL`; and
**archival is a post-finish transition that retains the original result** — it
never creates a new result, clears a result, or changes a result. The `result`
enum is unchanged (`white_win`, `black_win`, `draw`, `cancelled`). The SQL
constraint enforces the relationship (§7.3/§7.4) and the application
transition logic must preserve the same invariant. Archival is **not automated
and not implemented** in the initial release (§7.8); only the required
semantics are specified here.

| State | Meaning | Allowed commands |
|---|---|---|
| `WaitingForPlayers` | created, 0–1 seats | `JoinGame`, `CancelGame`* |
| `Ready` | 2 seats, not started | `StartGame`, `CancelGame`* |
| `Active` | in progress | all mutating game commands |
| `Finished` | terminal result recorded | `RequestSync`, `Ping` only |
| `Archived` | retained for history (deferred operation); **retains** the result recorded at `Finished` (OD-12) | `RequestSync`, `Ping` only |

\* Cancellation is modelled as `Resign`-like application outcome mapping to
`Finished` with `result = cancelled` (§5.3); there is no separate
`Cancelled` lifecycle state — the five states above are exhaustive.

\*\* **Rev. 6 note (P3-M2 delivered):** D-1 was owner-approved 2026-12-15
(ref `0a3ddab`) and P3-M2 landed the `CancelGame { game_id, command_id,
expected_version }` command with the `GameCancelled` event: **either seated
player** may cancel a game in `WaitingForPlayers` or `Ready`; the game
becomes `Finished` with `result = cancelled` and `version` +1. The
`Resign`-like-outcome wording above is historical. Post-cancellation
commands are rejected per the post-finish rejection below; the `cancelled`
subcode remains reserved (§10, §14A D-1) and is never emitted in P3-M2.

**Post-finish rejection:** any mutating command against a `Finished` or
`Archived` game ⇒ `GAME_NOT_ACTIVE` (subcode `already_finished`). Nothing is
persisted, version unchanged.

### 5.2 Seats and participation

- Exactly **two seats** (white, black). A player cannot hold both seats
  (enforced by `UNIQUE (game_id, player_id)`, §7.4).
- **Color assignment:** the creator chooses White or Black at `CreateGame`
  (**White default** — owner-approved decision #4, §14); the joiner takes the
  remaining seat. Recorded consistently in the lifecycle (§5.1), the command
  surface (§4.3), and the protocol envelope (§4.2).
- **Multiple devices per player:** one logical subscription per
  `(game_id, player_id)`, fanned out to all of that player's connections
  (§6.4).
- **Disconnect ≠ loss:** there are no clocks and no timeout forfeits, so a
  disconnected player does not lose. The game continues; the player may
  reconnect and resync (§6).
- **No spectators** in the initial release. Only seated players connect and
  issue commands.

### 5.3 Application outcomes

| Outcome | Trigger | Result recorded | Who |
|---|---|---|---|
| Resignation | `Resign` while `Active` | opponent color wins | either seated player |
| Draw agreement | `OfferDraw` + opponent `RespondDrawOffer(accept)` | `draw` | offeror + opponent |
| Cancellation | cancel while `WaitingForPlayers`/`Ready` | `cancelled` | either seated player |
| Checkmate / stalemate | chess-core on move application | chess-core result | mover |
| Granted draw claim | `ClaimDraw` evaluated granted (§5.6) | `draw` | claimer |
| Automatic draw | fivefold / 75-move / dead position detected by chess-core on move application | `draw` | mover |

`result` values: `white_win`, `black_win`, `draw`, `cancelled`. The
lifecycle invariant `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT
NULL` holds for all of them (§7.4; **OD-12**, §14C — owner-approved
2026-12-20): the enum itself is unchanged, and an `Archived` game retains the
result recorded when it reached `Finished`. Chess-rule outcomes (mate, stalemate, automatic draws) originate in
**chess-core**; application outcomes (resignation, draw agreement,
cancellation) originate in **game-server** and are never inferred from
chess-core.

### 5.4 First playable release scope

Draw **offers**, draw **responses**, chess-rule draw **claims**
(threefold/fifty-move), and **resignation** are all in the first playable
release. Clocks, AI, spectators, chat, tournaments, matchmaking/ratings,
leaderboards, Chess960, and PGN are excluded (§13).

### 5.5 Draw-offer policy (normative)

Draw offers are **application state** in `game-server` — not chess-core.

1. Either seated player may offer a draw while the game is `Active`.
2. **Only the opponent** may accept or decline a pending offer.
3. The **offeror may cancel** their own pending offer.
4. **No replacement:** a second offer while one is pending ⇒
   `DRAW_OFFER_NOT_PENDING` (subcode `offer_already_pending`).
5. **Any accepted move cancels** a pending offer (the offer was made against
   a position that no longer exists).
6. Resignation or any game termination **clears** the pending offer.
7. **No time expiry** — an offer persists until cancelled, declined,
   superseded by a move, or the game ends.
8. The snapshot carries `pending_draw_offer { offerer_player_id,
   created_at_version }` — `created_at_version` is the game version
   **immediately before** the accepted `OfferDraw` transition incremented
   the version (the resulting version is one greater), persisted with the
   pending offer (rule 10; ADR-0005 rev. 4 §12, §14A D-11), so a resyncing
   client can tell whether its pending-offer view is current. Clearing the
   offer creates no additional version transition beyond the clearing
   command's normal one.
9. **Responses are state-changing transitions (Stage 2.7):**
   - **Accept** ⇒ game `Finished(draw)` in the same transaction as the
     response; `version` +1; `DrawOfferResponded { accepted: true }` is
     published (§14A D-2).
   - **Decline** ⇒ the pending offer is **cleared** and `version` +1 — the
     decline is an accepted state-changing transition like any other (§6.1:
     every accepted state-changing command increments the version by
     exactly 1); `DrawOfferResponded { accepted: false }` is published; the
     post-decline snapshot reports `pending_draw_offer = null`. (Supersedes
     the rev. 2–6 "declining ⇒ no state change beyond the event" wording,
     which contradicted §6.1 and the §4.3 ack table.)
   - **Retry:** a same-`command_id` replay returns the **stored ack**
     (§8.2 steps 2/5) — the decline is **not** re-evaluated; a *fresh*
     decline after the first committed would fail `DRAW_OFFER_NOT_PENDING`
     (the offer is already cleared).
10. **Durable authoritative state (rev. 4 / ADR-0005 §12):** the pending
    offer is **persisted** in the `games` row
    (`pending_draw_offer_player_id` + `pending_draw_offer_created_at_version`),
    **survives a restart**, is reconstructed identically by repository reload
    (§7.5/§7.7), and is part of the authoritative snapshot. Setting or
    clearing it is **atomic** with the version bump and the accepted-command
    record (every clearing transition in rules 3/5/6/9 clears it in the same
    transaction); the offerer is always a seated player (§7.3/§7.4). No new
    restart transition or version is introduced — the offer/version semantics
    of rules 1–9 are unchanged.

Invalid transitions and their errors:

| Situation | Error |
|---|---|
| Respond when no offer is pending | `DRAW_OFFER_NOT_PENDING` / `no_pending_offer` |
| Respond by a non-opponent (offeror or third party) | `DRAW_OFFER_NOT_PENDING` / `not_opponent` |
| Offer while one is pending | `DRAW_OFFER_NOT_PENDING` / `offer_already_pending` |
| Offer/claim/resign while not `Active` | `GAME_NOT_ACTIVE` |
| Stale `expected_version` on any mutating command | `STALE_VERSION` (§8.2 step 9) |

### 5.6 Draw claims and automatic draws

- **Claimable rules** (player must claim): threefold repetition, fifty-move
  rule. The snapshot exposes `claimable_draws { threefold_repetition,
  fifty_move }` flags (set by chess-core after each move); flags never
  terminate the game — only a granted claim does.
- **Claim flow:** `ClaimDraw { rule }` ⇒ server validates (seat, turn,
  active, expected_version) ⇒ chess-core evaluates against the current
  position ⇒ **granted**: game `Finished(draw)` (version +1);
  **inadmissible**: no state change, no version bump, answered by
  `CommandAck::DrawClaimResult { granted: false, reason }` — an inadmissible
  claim is a *processed command with a negative evaluation*, not an error
  (this is why the §10 taxonomy has no draw-claim error code).
- **Automatic draws** (no claim needed): fivefold repetition, 75-move rule
  (halfmove ≥ 150), dead position — detected by chess-core when a move is
  applied; the game ends `Finished(draw)` in that move's transaction.
- **Repetition identity** uses chess-core's normalized `RepetitionKey`
  (piece placement, side to move, castling availability, legally-available
  en-passant only). This is chess-core's responsibility; game-server does
  not reimplement it.
- **Superseded (rev. 2 §5.7):** the FIDE §9.5.3 incorrect-claim **+120 s
  time penalty** and its durable ledger (outcomes C/D, deferred
  `clock_penalty_applied` catch-up) are **dropped with clocks**. Without a
  clock there is no time to penalize. Claim evaluation and automatic draws
  remain; the penalty is a documented exclusion, revisit only if clocks are
  ever introduced.

### 5.7 Clocks

**Excluded from the initial release** (§13). No tick loop, no flag fall, no
timeout forfeit, no penalty ledger, no clock recovery. Disconnect ≠ loss
(§5.2) precisely because there is no clock to run out.

---

## 6. Snapshot and event synchronization

### 6.1 Single game version

Every game carries **one monotonic `version: u64`**, starting at 0 at
creation. It increments by **exactly 1** for every accepted state-changing
command (join, start, move, offer, cancel, respond — **accept and decline
alike** (Stage 2.7, §5.5 rule 9), claim-granted, resign, cancellation,
automatic-draw-on-move). Non-mutating commands (`RequestSync`,
`Ping`) and rejected commands never advance it. `CreateGame` does not
increment — it **starts** the counter at 0, and its ack reports `version =
0` (§4.2; the §8.8 replay path returns that stored value). This **replaces** the rev. 2
three-version scheme (`server_seq`/`pos_version`/`game_version`): one
counter, one meaning, carried on every event, ack, and snapshot.

### 6.2 Sync contract

```text
client                                server
  │  RequestSync { game_id, since_version: L }   (L = 0 for full)
  ├──────────────────────────────────▶│
  │                                   │ authorize membership (§9.4)
  │                                   │ register subscription (§6.3) + read snapshot at current N
  │  Snapshot { version: N, ... }     │
  │◀──────────────────────────────────┤
  │  GameEvent { version: N+1 } ...   │  (only if N > L; else nothing missed)
  │◀──────────────────────────────────┤
```

Snapshot contents:

```text
Snapshot {
  game_id, version, lifecycle_state,
  initial_fen, current_fen,
  seats: [ { player_id, color } ],
  side_to_move, halfmove_clock, move_count,
  result?, pending_draw_offer? { offerer_player_id, created_at_version },
  claimable_draws { threefold_repetition, fifty_move },
  created_at, updated_at
}
```

`pending_draw_offer` is **durable authoritative state** (rev. 4 / ADR-0005
§12): it is persisted in the `games` row, survives a restart, and is
reconstructed identically by repository reload (§7.5/§7.7) — a resyncing
client always sees the same offer view the server holds, before and after a
restart. Its set/clear is atomic with the version bump (§5.5 rule 10).

Client contract (normative):

- Track `last_applied_version`.
- `GameEvent` with envelope `version == last_applied + 1` ⇒ apply, advance.
- `GameEvent` with envelope `version > last_applied + 1` ⇒ **gap** ⇒
  `RequestSync` for a fresh snapshot.
- `GameEvent` with envelope `version <= last_applied` ⇒ duplicate/stale ⇒
  **discard** (idempotent).
- `Snapshot` ⇒ if `version >= last_applied_version`, replace local state
  and set `last_applied_version = version`; if `version < last_applied_version`,
  **discard** the snapshot as stale (a later state is already applied)
  (rev. 11 / §14B AM-2 — approved amendment; makes retry duplicates
  idempotent, §7.3d). Event rules unchanged: `version == last_applied + 1`
  ⇒ apply, advance; `> last_applied + 1` ⇒ gap ⇒ `RequestSync`;
  `<= last_applied` ⇒ duplicate/stale ⇒ discard.
- `Error(STALE_VERSION)` ⇒ `RequestSync` (the error carries
  `current_version` to help, but the client always re-syncs from a
  snapshot, never patches from the error).
- Optimistic moves: the client may apply locally and predict `version+1`;
  `CommandAck::MoveAccepted` confirms/corrects; on rejection the optimistic
  move rolls back to server state.
- **Terminal moves (Stage 2.7):** when a `MoveApplied` ends the game, the
  server follows it with an authoritative `Snapshot` at the **same**
  `version` (§4.4). The client must not finalize a game result from local
  chess-core inference — the pushed `Snapshot` is the sole authoritative
  source of `result`; if it is missed, the §6.2 resync path converges on
  it regardless.

The version compared here is the **`GameEvent` envelope's** `version`
(§4.4) — payloads never carry a competing version number.

### 6.3 Snapshot/subscription race — mechanism (normative)

**Sending a snapshot and *then* subscribing is not safe**: a transition
could commit between the snapshot read and the subscription registration,
and its event would be lost (the client already snapshotted *before* it and
is not subscribed to receive it).

The mechanism that closes this race:

1. Each game session is owned by a **single task** (or protected by a
   per-game mutex) that serializes all state transitions, subscription
   registration, and snapshot reads.
2. On `RequestSync`, the session task **registers the connection as a
   subscriber first, then reads the snapshot at the current version `N`,
   then releases the lock and sends** — all three under the same
   serialization point.
3. Any transition that commits *before* the lock is acquired has version
   `<= N` and is already reflected in the snapshot. Any transition that
   commits *after* the lock is released acquires it later, sees the
   subscriber registered, and delivers its event (version `> N`).
4. Therefore **no committed transition can fall between snapshot capture
   and subscription**. The client-side dedup rule (§6.2) handles network
   replays; the server-side ordering handles the race.

In-memory state advances only after a durable commit (§8.2), so a snapshot
is always a committed state; a crash between snapshot-send and event-delivery
loses nothing durable — the client resyncs by version gap on reconnect.

### 6.4 Fan-out keyed by logical subscription (multi-device)

- Fan-out is keyed by **logical subscription** `(game_id, player_id)`, not
  by connection. Each subscription holds the set of that player's live
  connections (browser tabs, desktop, mobile).
- On a committed transition, the server builds one `GameEvent` at the new
  version — **envelope `{ game_id, version, event }`** (§4.4), the payload
  carrying only actor/transition fields — and delivers it to **every
  connection of every subscription** of that game. All of a player's devices
  receive the same event stream. Because the envelope carries `game_id`,
  routing and versioning are identical for every payload variant and every
  subscription.
- Disconnect removes one connection from the subscription; the subscription
  survives while ≥1 connection remains. When the last device disconnects the
  subscription is dropped — state changes while nobody is connected are
  simply not delivered; on reconnect the client `RequestSync`s and gets a
  snapshot (§6.2). Disconnect never forfeits (§5.2).
- A reconnecting player's new connection joins the same subscription; there
  is no "replace the old connection" rule (multi-device is legal), and no
  `replaced` event (superseded rev. 2 §4.3).
- The event envelope is **assembled at the fan-out boundary**: each
  subscription's delivery is one encoded `ServerMessage` wrapping the shared
  `GameEvent` envelope, so no per-connection duplication of `game_id` or
  `version` occurs.
- **Terminal-move delivery (Stage 2.7):** when a committed move ends the
  game, the fan-out boundary delivers the `MoveApplied` event **and then an
  authoritative `Snapshot` at the same `version`** to every subscription of
  that game, in that order (§4.4 terminal move result delivery). The
  snapshot is a read of the committed state — it issues no new version and
  no second event.
- **Per-connection initialization (rev. 11 / §14B AM-4 — approved
  2026-12-19; Round 56 clarification):** every **physical** connection is
  initialized on its own boundary, independently of the subscription's other
  connections:
  (1) register the connection (its delivery channel is created under the
  per-game lock); (2) capture **its own** authoritative snapshot at a
  defined serialization boundary; (3) establish **that connection's own**
  watermark from the captured snapshot version; (4) enqueue the initial
  snapshot to that connection's channel as its first frame; (5) activate
  normal event delivery for that connection.
  Steps (1)–(5) are **one atomic critical section** under the per-game lock:
  channel creation, snapshot read, and watermark establishment cannot be
  observed separately. A concurrent recipient-set recomputation therefore
  observes either "not registered" or "registered with its own snapshot
  version", never an intermediate — so a device that registers while an
  outbox row is in flight is either included (its watermark is below the row
  version) or subsumed by its own fresh snapshot.
  Guarantee: **no event that should follow the snapshot is delivered before
  the snapshot is enqueued** — later events are enqueued to the channel only
  after registration completes. A second device joining an existing
  subscription gets **its own** boundary (it does not reuse the existing
  device's watermark), and its initialization does not block
  already-initialized connections. The subscription lifetime rule above is
  unchanged: the subscription survives while ≥1 connection remains and is
  dropped when the last disconnects — no persistent empty-audience
  subscriptions exist.
- **Ordering guarantee (rev. 11 / §14B AM-1 — approved 2026-12-19; Round 56
  extended):** for a terminal transition, the terminal event is delivered
  **before** the authoritative snapshot at the same version — **both at the
  outbox-row level and on every individual connection**.
  - *Outbox-row level:* the terminal transition inserts the event row and the
    snapshot row in one transaction, and head-only claim ordering (§7.3d)
    delivers the event row before the snapshot row becomes head — under any
    worker interleaving. No cross-row locking is required.
  - *Per-connection level:* the snapshot row is not claimed until the event
    row is dispatched, and dispatch requires **every** eligible connection to
    reach a terminal outcome (§7.3d), so no connection can be sent the
    snapshot before its event is resolved. Each connection's delivery channel
    is FIFO and owned by exactly one process, with messages enqueued in
    claim order.
  - **Invariant: no later snapshot may be written on a connection while an
    earlier terminal event for that connection is unresolved.**
- **Per-connection delivery contract (Round 56, R57-1 corrected, Round 58
  corrected, Round 59 corrected, normative):** each connection's delivery queue
  is drained **strictly FIFO, one message at a time** (`take_one`), and every
  completion handle is resolved **exactly once**. A write failure resolves that
  message as **retryable-failed**, after which the writer applies the
  **row-identity drain-continuation rule** (R59-2; replaces the Round 58
  unconditional halt): the writer takes the next message once via `take_one()`
  and compares its **outbox row identity** (`game_id`, `version`, `kind` —
  fields already carried on `OutboxMessage`; the failed message's identity is a
  writer-local variable; no interface change, no fourth public operation).
  **Queue empty** ⇒ effective halt: the writer blocks on the wake-up notify,
  the connection stays registered, and the next attempt is lease-driven.
  **Same row identity** ⇒ a permitted same-row reclaim duplicate ⇒ write and
  continue draining. **Different row identity** ⇒ a legitimate successor of an
  already-dispatched row ⇒ write and continue draining (reachable only when the
  failed row's pair aggregate reached `Written` via another attempt). An
  **impermissible successor** (a different row while the failed row is
  undispatched) cannot occur under head-only claim — a defensive assertion; if
  ever observed, the writer pushes it back via `push()` (append, never reorder)
  and halts. **No busy loop:** each `take_one()` removes one message, and the
  failed message is never retried by the writer.
  - **At most one outstanding outbox message per (physical connection, game
    subscription) channel (R58-1, wording corrected by R59-1, bound corrected
    by R60-2, normative).** The bound distinguishes **queued** messages from
    the writer's **in-flight** message. Normal operation: each channel holds at
    at most one outstanding message. Concurrent-worker reclaim overlap: the
    same channel may additionally hold **same-row** duplicates, and there is
    **no finite maximum** — the count equals the number of dispatch attempts
    made while prior attempts are outstanding, and the worst case is
    **unbounded** (a stuck writer lets every lease expiry install another
    same-row duplicate). The Round 56/57 "retry lands ahead of any successors"
    claim is **retracted** — with ordinary FIFO `push` a retry appends and never
    overtakes an existing same-row duplicate. The AM-4 initial snapshot is the
    channel's **first frame** (it precedes every outbox row message and is not
    an outbox row message). The only multi-message state is the
    **concurrent-worker reclaim overlap** (worker A enqueues, its lease expires
    before completion, worker B reclaims and enqueues the duplicate), fenced by
    claim-token read-back and mark fencing, deduplicated per AM-2, and
    FIFO-safe. **Correctness is bound-independent:** every duplicate is
    FIFO-appended (never reordered), resolved exactly once, and merged by a
    monotone, order-independent merge, so any count — including unbounded —
    yields the same aggregate, the same barrier outcome, and the same AM-1
    ordering. Bounding is **operational only**: lease length and worker count
    (IC-6), the barrier wait bound (IC-9), `attempts` alerting (IC-10), and —
    in P3-M4 — `send_timeout` and half-open detection closing a stuck
    connection. No `push_front` and no fourth channel operation are added.
  - **Per-`(row, connection)` outcome aggregation (R59-3, mechanism added by
    R60-1, normative).** Under the reclaim overlap a single `(row, connection)`
    may receive several completion attempts; the barrier aggregates them
    deterministically: **any attempt written ⇒ written; else any disconnected
    ⇒ disconnected; else failed; else pending**. A stale worker's failure never
    overrides a peer's write, and a stale worker's mark attempt returns 0 rows
    (token fencing). The writer records each resolution under the message's row
    identity so the barrier reads the aggregate rather than a single attempt.
    **The shared mechanism (R60-1)** is a **process-local
    `PairCompletionRegistry` owned by the game's outbox dispatcher** — M3.2
    scope, no schema change, no new `OutboxMessage` field, and **no fourth
    public channel operation** (`ConnectionChannel` remains exactly
    `push` / `take_one` / `resolve_all`):
    - **Key and lattice.** Key = the outbox row's
      `UNIQUE (game_id, version, kind)` triple **plus** the physical connection
      identity; value = `PairOutcome` with the lattice
      `Pending < Failed < Disconnected < Written`, plus a `changed: Notify`
      for barrier wake-up.
    - **Registration.** The claiming worker registers a `Pending` entry for
      **every** `c ∈ E` inside the claim step's `L_game` critical section,
      **before** any `push`, as a **monotone merge that is a no-op over an
      existing entry** — a retry therefore never erases a prior outcome.
    - **Reporting.** Every resolving party — writer success, write failure,
      drain continuation, `resolve_all`, and the R58-2
      cancellation-while-registered drop (recorded by the **connection
      lifecycle**, which owns the writer join handle) — calls `record(key,
      outcome)` under the registry mutex immediately after resolving, then
      notifies. **`record` is merge-if-present, drop-if-absent (R61-2):** if the
      key exists the merge applies; if the key is **absent** the outcome is
      **dropped** — no entry is created and **no notify** is issued, because the
      retirement that made the key absent already notified.
    - **Merge.** The maximum over the lattice, **monotone and commutative**, so
      recording order is irrelevant and a stale `Failed` never lowers a peer's
      `Written`.
    - **Barrier read (R61-1 corrected; R62-1/R62-2 verified against Tokio
      1.54.2).** The barrier performs a short mutex read per captured `c ∈ E`
      with **no other lock held**, and waits on `changed` while any aggregate is
      `Pending` (bounded by IC-9) using the **create-before-read** protocol:
      **create** the `Notified` future (`let notified = changed.notified();
      tokio::pin!(notified);`) **before** the read, `enable()` it only when the
      notification strategy also uses `notify_one()` (**optional** for
      `notify_waiters()`), `await` it only while the aggregate is still
      `Pending`, **create a fresh future each iteration** (a completed future is
      fused and never reused), and **re-read after every wake-up**. An **absent
      entry is terminal**: unregistered ⇒ `Disconnected` per R58-2; registered ⇒
      a peer already marked and cleanup (a) ran. *Absent + registered +
      undispatched* **never arises** (asserted in tests). Notifying after every
      mutation is **necessary but not sufficient**: `notify_waiters()` wakes only
      waiters **already created**, so a notify issued between the read and the
      would-be wait is lost — but a notify issued **after the future is created
      and before the read** is received, and the read already observes the
      terminal state, so the iteration breaks without awaiting. `notify_one()`
      alone is **rejected** — one stored permit cannot serve N barrier waiters.
      **No lock is held across the create, the read, or the await**; a cancelled
      waiter unregisters on **drop** (there is no `Notified::disable()`).
    - **Attempt association.** The key is **attempt-agnostic**; per-attempt
      attribution stays in the durable `attempts` field and the claim-token
      history. **No fencing is added on the record path** — the durable fence
      remains the claim token validated at the mark.
    - **Cleanup (R61-2 corrected).** (a) the marking worker removes that row's
      entries for **all** connections under `L_game` and notifies; (b) the
      disconnect critical section removes the disconnecting connection's entries
      under `L_game` (a reconnect is a new physical identity per AM-4); (c) lease
      expiry changes nothing; (d) cancellation records `Failed`, and the entry
      persists until resolution or cleanup; (e) a restart leaves the registry
      **empty**, with rows undispatched and reclaimable — **no durable state
      required**. A record racing a cleanup finds the key **absent** and is
      **dropped**: **no entry is re-created**, so no orphan accumulates for a
      marked row or an unregistered connection. The Round 60 claim that such a
      record "may re-insert a terminal entry … removed when its row is marked"
      is **corrected** — for a marked row cleanup (a) never runs again (a row is
      marked exactly once), so a re-inserted entry would be a **permanent**
      orphan. **Registration is the sole creator of entries**; each key is
      **created at most once and removed at most once** per process lifetime,
      which **proves** the registry is bounded by the number of **live** `(row,
      connection)` pairs. **No tombstones, no new field, no new lock, no
      lock-order change.**
    - **Lock order.** `L_game` → registry mutex → channel mutex; the registry
      mutex is released **before** any `push` and is a **leaf** on the record
      path. The order is acyclic and **no lock is held across any await or
      notify** — including the barrier's enable, read, and `await` (R61-1).
    - **Durable variant (Option B) evaluated and rejected.** Persisting
      per-`(row, connection)` outcomes would add a schema change (against
      **OD-1**), a transaction-ownership question (the writer resolves outside
      any DB transaction), retry/replay logic, cleanup, and write amplification,
      with **no correctness gain**: under R13 single-instance the only consumer
      of the aggregate is the in-process barrier, and the durable source of
      truth is already the outbox row plus the claim token. For the eventual
      multi-instance migration (a P4 limitation) a durable or distributed
      coordination would replace the registry behind the **same barrier rule**,
      and the barrier interface does not change.
  - **Disconnection vs writer termination (R58-2, normative).** A dropped
    `oneshot::Sender` proves only that the channel/writer is gone — cancellation
    or panic can also drop it. **Actual physical disconnect** is the connection
    lifecycle removing the connection under `L_game` and resolving every queued
    and in-flight completion handle **exactly once** as **disconnected** (queued
    via `resolve_all`; the in-flight handle via the writer observing the close);
    this is the **only** case in which disconnected is a terminal success
    outcome. An **unexpected writer cancellation or panic while the connection
    is still registered** resolves the in-flight handle **failed** (non-terminal,
    blocks the mark) and leaves queued handles unresolved until the lifecycle
    (owner of the writer's join handle) either restarts the writer (queued
    handles retained; drain resumes) or removes the connection (all handles
    resolve disconnected).
  - **Writer wake-up (R58-3, normative).** The channel carries internal `closed`
    and `Notify` state (not a fourth public operation — the interface remains
    `push` / `take_one` / `resolve_all`): `push` enqueues under the queue mutex
    and then notifies; the writer takes one message when present and otherwise
    blocks on the notification, re-checking the queue on wake; the close path
    sets `closed` under the mutex and then notifies; the writer drains until the
    queue is empty before waiting, so there is no lost-wakeup race and a halted
    writer resumes on a retry install.
  A disconnected device recovers by reconnecting and receiving a fresh
  authoritative snapshot at a version ≥ the interrupted one. Full contract:
  ADR-0005 §13 and `plans/p3-m3.2-postgres-outbox.md` §3.3/§3.4.

### 6.5 Why no durable `game_events` table initially

A durable per-event log is **not required** for the initial release:

1. Every transition is **durably committed before it is published**: with the
   transactional outbox the notification intent is inserted **inside** the
   transition transaction (§8.2 step 11, §7.3d), and in-memory state advances
   only after the commit (§8.2 step 13). The durable record is the game record
   + move history + command records (§7) — not an event stream.
2. Clients detect any gap by **version comparison** and recover with an
   authoritative **snapshot** (§6.2); the subscribe-then-snapshot mechanism
   (§6.3) closes the only race that could otherwise lose an event.
3. The events themselves are **derived** from the durable record (replay of
   `initial_fen` + ordered UCI), so a durable *event history* would be
   redundant storage with no new guarantee.
4. **Durable replay/audit is a future extension**: if event history must
   survive beyond snapshot recovery (e.g. audit, analytics), a `game_events`
   table is added then — explicitly deferred, not assumed now.

**Clarification (rev. 11, Round 56): the outbox is not an event log.** The
`notification_outbox` table is a **durable notification-delivery coordination
mechanism** that stores delivery and recovery payloads. It is **not** the
canonical chess-game history and **not** an event-sourcing model:

- the authoritative game state and move history remain `games` +
  `game_moves` + `initial_fen` (§7.5); canonical reconstruction reads those,
  never the outbox;
- the outbox is **keyed by delivery state** (`dispatched_at`, `claimed_at`,
  `claim_owner`, `claim_token`, `claim_expires_at`), not by an append-only
  event sequence;
- it holds at most one event row and one snapshot row per version, and is not
  an append-only log of the game's event history;
- **no replay-from-outbox recovery path exists** — recovery reads the durable
  game record (§7.5).

So event payloads **are** stored in the outbox, as delivery records, not as
history. Points 1–4 above are unchanged by this: the rationale is that a
durable *event history* is not required, not that no event payload is ever
persisted. See ADR-0005 §13 and `plans/p3-m3.2-postgres-outbox.md` §15.

### 6.6 Client state machine

```text
Connecting ──upgrade ok──▶ Ready ──RequestSync──▶ Syncing ──Snapshot──▶ Live
   ▲                        │                        │                     │
   │                   401/err                   gap/STALE              socket drop
   │                        ▼                        ▼                     ▼
 (backoff retry)          Failed ◀────────────  RequestSync  ◀────────────┘
```

The client persists `(game_id, last_applied_version)` locally for resume
across restart; on reopen it re-authenticates (upgrade) and `RequestSync`s
from its watermark. Which state survives a page refresh vs a server
restart — and how the same `PlayerId` is re-established in each case — is
specified by the four state layers in §9.3.

---

## 7. Persistence

### 7.1 Providers

| Provider | Role | Guarantees | Limitations |
|---|---|---|---|
| **PostgreSQL** | **Authoritative in production** | Transactions, unique constraints, concurrency safety, restart recovery | Requires a running PG instance |
| **File adapter** | **Dev/test only** | Atomic whole-document replacement, corruption detection | **Single-process only** — no cross-process locking; two servers sharing a data dir are undefined; not a production store |
| **Redis** | **Not used** | — | Excluded (§13); no Redis as authoritative or ephemeral store |

The provider is chosen by config; config validation **rejects the file
adapter when the production flag is set**. Both implement the same
`GameRepository` trait (§7.2).

### 7.2 Repository abstractions (game-server)

```text
trait GameRepository: Send + Sync {
  async fn create_game(...) -> Result<CreatedGame, RepoError>
      // the §8.8 CreateGame transaction, as one atomic unit
      // (games + game_players + create_requests; token hash + envelope);
      // rev. 4 (§8.8/ADR-0005 §11): the repository generates game_id +
      // token and returns CreatedGame { record, invitation_token }
  async fn load_game(game_id) -> Result<Option<GameRecord>, RepoError>
  async fn load_active_games(...) -> Result<Vec<GameRecord>, RepoError>
      // restart recovery: every game with non-terminal state (§7.7)
  async fn commit_transition(transition: Transition) -> Result<CommitResult, RepoError>
      // the §8.2 transaction IN FULL, as one atomic unit
}
```

**Transaction ownership (normative — Stage 3.0, §14A D-9).** The repository
owns the **complete** state-dependent transaction. All state-dependent
checks — membership/authorization, lifecycle preconditions, legality,
expected-version — execute **inside** the adapter's transaction against the
locked, up-to-date row (§8.2 steps 4–9), never against a pre-lock stale copy
  held by the caller. `commit_transition` persists, in one atomic unit: the
  transition (lifecycle change, move rows, version bump), the `game_commands`
  command record (including the stored ack payload and `resulting_version`,
  §7.3), and the notification intent — **as transactional outbox rows**
  (§7.3d; rev. 11 / §14A D-12, owner-approved 2026-12-19); `create_game`
  owns the §8.8 creation
transaction **and generates the new `GameId` and the invitation token itself**
(rev. 4 — §8.8/ADR-0005 §11: the caller supplies neither). There is **no
separate `record_command_result`** method — a command result recorded outside
its transition transaction would break the atomicity the idempotency contract
depends on (§8.4/§8.5). `list_open_games` is **deferred to P4** (lobby)
together with `GameSummary` (§14A D-3); it is not part of P3-M3.

**`CreatedGame` — the recoverable creation result (rev. 4 / ADR-0005 §11).**
`create_game` returns `CreatedGame { record: GameRecord, invitation_token:
InvitationToken }`, not a bare `GameRecord`. Both field types are
`chess-models` types; `CreatedGame` is owned by the **game-server repository
boundary**, is **not** a `chess-models` type, and derives **no**
`Serialize`/`Deserialize` (it carries the plaintext token). The repository
public API must **not** depend on `registry::CommandAck`; the **registry**
maps `CreatedGame` → `CommandAck::GameCreated`. `GameRecord` is unchanged — it
still carries only `invitation_token_hash` and `invitation_token_encrypted`,
never the plaintext. The plaintext token exists **only** in transient memory
(the `CreatedGame` result and the reconstructed `GameCreated` ack), never
persisted, logged, echoed, or included in any snapshot/event (§9.6). A
same-key/same-payload retry returns the **original** `game_id` **and the
original token value** — before and after a restart — recovered from the §8.8
envelope; a different payload under the same key ⇒ `DUPLICATE_COMMAND`
(§8.8). Missing/invalid recovery key with durable recovery enabled ⇒ **fail
closed** (no substitute key, no newly generated retry token, no silent
non-recoverable fallback). The §9.6/§8.8 cryptographic contract is preserved
verbatim; the D-5 "hash-only" boundary governs **stored** values and is not
weakened — the plaintext token is transient memory only (the P3-M2 registry's
transient accepted-command ack cache is the precedent). The restart-recovery
guarantee applies to the **durable** adapters (PostgreSQL, file); the
test-only in-memory fake's non-durability is unchanged.

`Transition` bundles the candidate transition data (lifecycle change, move
row(s), version bump, command identity + payload hash, notification intent)
so the whole thing commits (or rolls back) together; `CommitResult` carries
the committed `version` and the reconstructed accepted ack. `RepoError`
maps to the §10 taxonomy: persistence failures ⇒ `INTERNAL_ERROR`
(subcode `persistence`); `DUPLICATE_COMMAND`/`STALE_VERSION`/
`conflicting_payload` surface through the sequence's own rejection paths
(§8.2/§8.4), not as opaque repository errors. Domain models
(`chess-models`) are kept separate from any DB row types inside the
adapters; `GameRecord` is a `chess-models` type per §14A D-3
(**approved 2026-12-15**). With durable persistence the in-memory `GameRegistry`
becomes a **post-commit
projection/cache**, rebuilt from the repository at startup (§7.7 restart
recovery) — it is no longer the authoritative store.

### 7.3 Schema (PostgreSQL; mirrored by the file adapter document)

```text
games(
  id              UUID PRIMARY KEY,
  lifecycle_state TEXT NOT NULL CHECK (lifecycle_state IN
                    ('waiting_for_players','ready','active','finished','archived')),
  initial_fen     TEXT NOT NULL,
  current_version BIGINT NOT NULL DEFAULT 0 CHECK (current_version >= 0),
  result          TEXT NULL CHECK (result IS NULL OR result IN
                    ('white_win','black_win','draw','cancelled')),
  result_reason   TEXT NULL,
  created_at      TIMESTAMPTZ NOT NULL,
  updated_at      TIMESTAMPTZ NOT NULL,
  finished_at     TIMESTAMPTZ NULL,
  archived_at     TIMESTAMPTZ NULL,
  invitation_token_hash         BYTEA NOT NULL CHECK (octet_length(invitation_token_hash) = 32),
                                                   -- SHA-256 digest, exactly 32 bytes (§9.6); the verification value (Stage 2.8)
  invitation_token_encrypted    BYTEA NULL,      -- AES-256-GCM envelope of the raw token; recovery-only, §8.8 (Stage 2.7; envelope §8.8, Stage 2.8)
  pending_draw_offer_player_id          UUID NULL,  -- rev. 4 / ADR-0005 §12: offerer seat of the durable pending draw offer
  pending_draw_offer_created_at_version BIGINT NULL, -- game version immediately before the offer-creation bump (§5.5 rule 10)
  CHECK ((lifecycle_state IN ('finished', 'archived')) = (result IS NOT NULL)),
                                                   -- OD-12 (§14C): a result is required in exactly the two
                                                   -- terminal states; archival retains the finished result
  CHECK ((pending_draw_offer_player_id IS NULL) = (pending_draw_offer_created_at_version IS NULL)),
  -- rev. 4 / ADR-0005 §12: the offerer must be a seated player. Expressed as a
  -- composite FK to game_players(game_id, player_id) [game_players already
  -- carries UNIQUE (game_id, player_id), §7.4]:
  --   FOREIGN KEY (id, pending_draw_offer_player_id)
  --     REFERENCES game_players (game_id, player_id)
  -- Added via ALTER TABLE after game_players exists (circular with
  -- game_players.game_id → games.id); benign under MATCH SIMPLE — the FK is not
  -- enforced while pending_draw_offer_player_id IS NULL (a game is created with
  -- no offer), and games are never deleted (§7.8), so no ON DELETE action is
  -- needed. The file adapter (no real FK) enforces offerer-is-seated in its
  -- transactional write path. P3-M3 acceptance tests offerer-is-seated either way.
)

game_players(
  game_id   UUID NOT NULL REFERENCES games(id),
  player_id UUID NOT NULL,
  color     TEXT NOT NULL CHECK (color IN ('white','black')),
  joined_at TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, color),      -- at most one player per color (unique seats)
  UNIQUE (game_id, player_id)   -- a player cannot hold both seats
)

game_moves(
  game_id    UUID NOT NULL REFERENCES games(id),
  ply        INT  NOT NULL CHECK (ply > 0),
  uci        TEXT NOT NULL,          -- authoritative move record
  san        TEXT NULL,              -- derived, display only (§7.5)
  created_at TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, ply)              -- unique, ordered move indices
)

game_commands(
  game_id          UUID NOT NULL REFERENCES games(id),
  player_id        UUID NOT NULL,
  command_id       UUID NOT NULL,
  payload_hash     BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
                                                    -- raw 32-byte canonical digest (§7.3a; Stage 3.0, D-10)
  resulting_version BIGINT NOT NULL CHECK (resulting_version >= 0),
                                                    -- the version the recorded ack reports; accepted
                                                    -- no-ops record the UNCHANGED current version (D-6/D-7)
  ack_payload      TEXT NOT NULL,    -- versioned JSON envelope of the full ACCEPTED CommandAck
                                     -- ("{\"v\":1, …}"); §7.3b (Stage 3.0, D-6). `GameCreated` is
                                     -- NEVER stored here — creation acks are reconstructed per §8.8
  created_at       TIMESTAMPTZ NOT NULL,
  UNIQUE (game_id, player_id, command_id)   -- idempotency key scope
)
-- Rev. 9 (Stage 3.0, D-7): the rev. 8 `outcome`/`error_code` columns are REMOVED.
-- Every recorded row is an accepted/processed command (P3-M2 parity — §7.3c);
-- ordinary rejections are not persisted and are re-validated on retry (§8.2).

create_requests(
  player_id        UUID NOT NULL,
  command_id       UUID NOT NULL,
  payload_hash     BYTEA NOT NULL CHECK (octet_length(payload_hash) = 32),
                                                    -- raw 32-byte canonical digest (D-10)
  game_id          UUID NOT NULL REFERENCES games(id),
  created_at       TIMESTAMPTZ NOT NULL,
  UNIQUE (player_id, command_id)     -- CreateGame idempotency key scope (§8.8, Stage 2.7)
)

notification_outbox(
  id               BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  game_id          UUID        NOT NULL REFERENCES games(id),
  version          BIGINT      NOT NULL CHECK (version >= 0),
  kind             TEXT        NOT NULL CHECK (kind IN ('event', 'snapshot')),
  payload          TEXT        NOT NULL,   -- versioned JSON envelope of the ServerMessage payload ("{\"v\":1, …}"); never a token
  created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
  attempts         INT         NOT NULL DEFAULT 0,
  dispatched_at    TIMESTAMPTZ NULL,
  claimed_at       TIMESTAMPTZ NULL,
  claim_owner      TEXT        NULL,
  claim_token      UUID        NOT NULL DEFAULT gen_random_uuid(),
  claim_expires_at TIMESTAMPTZ NULL,
  UNIQUE (game_id, version, kind),          -- ≤1 event row and ≤1 snapshot row per version
  CHECK (version <> 0 OR kind = 'event')    -- version 0 carries only the GameCreatedEvent (§8.8)
)
-- Head-only claim index (rev. 11 / D-12): undispatched rows only.
CREATE INDEX idx_outbox_head ON notification_outbox (game_id, version)
  WHERE dispatched_at IS NULL;
-- Ordering key (identical in head selection, head determination, tests):
--   ORDER BY version ASC, (kind = 'snapshot')::int ASC, id ASC
--   (event ranks before snapshot at equal version — §7.3d, AM-1).
```

**§7.3a Payload-hash representation (Stage 3.0, D-10).** Both
`payload_hash` columns are **raw 32-byte `BYTEA`** holding the canonical
SHA-256 digest produced by the existing server-side canonicalization
(`conv::payload_hash`) — the **algorithm and input normalization are
unchanged**; only the storage representation moves from unpinned `TEXT` to
`BYTEA`, consistent with `invitation_token_hash`. The file adapter stores
the digest as **lowercase hex** (exactly 64 hex characters) in JSON
documents; equality semantics are exact byte equality of the decoded
32-byte digests. Payload-hash comparison is duplicate detection, **not** a
security comparison — constant-time comparison is not required here (it
remains required for the token-digest check, §9.6).

**§7.3b Durable ack representation (Stage 3.0, D-6).** The §8.2 replay
path returns the **stored result** — the original accepted ack. For
commands of an existing game that stored result is the `game_commands`
row: `ack_payload` holds a **versioned JSON envelope** (`{"v": 1, …}`)
serialized from the full accepted `CommandAck` variant (`MoveAccepted`,
`DrawClaimResult`, `CommandAccepted`), strictly deserialized on replay with
these rules:

- unknown `v` ⇒ fail closed (`INTERNAL_ERROR`, subcode `persistence`);
  deserialization failure ⇒ fail closed, never a fallback to re-derivation;
- the parsed ack's `version` **must equal** the row's `resulting_version`
  (defensive load-time check; mismatch ⇒ fail closed);
- **accepted no-ops** (a processed-but-not-granted draw claim —
  `DrawClaimResult { granted: false }`, no transition, no version bump) are
  recorded as accepted commands with `resulting_version` equal to the
  **unchanged** current version, so `ack.version == resulting_version`
  holds for every row;
- **normative security invariant:** `ack_payload` is written **only** for
  commands of an existing game. `CommandAck::GameCreated` is **never**
  stored here — a creation ack contains the plaintext invitation token, and
  creation acks are reconstructed on replay per §8.8 from `create_requests`
  + `games.invitation_token_encrypted`. P3-M3 acceptance includes a test
  asserting no stored ack payload contains a token.

**§7.3c Rejected-command policy (Stage 3.0, D-7).** Every `game_commands`
row is an **accepted/processed** command — P3-M2 parity (the in-memory
`RecordedCommand` store records accepted commands only; rejections are not
recorded). A retried **ordinary rejection** (stale version, illegal move,
wrong lifecycle, seat conflict) is **re-validated against current state** on
retry — it is not persisted and therefore **not permanently replayable** as
a rejection; this matches the §8.2 sequence (rejections return `Error`,
never a stored ack). An **accepted no-op** *is* persisted — it produced an
ack under the §4.4 contract, so the idempotency store must replay it
(§7.3b). Persisting a `rejected` outcome (replayable rejections) would be a
**different semantic** requiring a new explicit owner decision before any
schema or code change; it is **not** proposed here.

`games.invitation_token_hash` is **PostgreSQL `BYTEA NOT NULL` holding
exactly 32 digest bytes** (Stage 2.8) — the raw SHA-256 output of the §9.6
hashing contract, enforced by the `octet_length(...) = 32` `CHECK`. No
textual (hex/base64) encoding is used at rest; the in-memory dev/test store
keeps the same raw 32-byte value, and comparisons are fixed-size
constant-time comparisons of the two 32-byte digests (§9.6 verification
procedure).

`games.invitation_token_encrypted` is **recovery-only** (Stage 2.7, §8.8):
it stores the **AES-256-GCM encryption envelope** of the raw token under a
single server-managed data key held in server configuration (never in the
database, never in logs) — exact binary layout, nonce, tag, AAD, and
key-version rules are normative in **§8.8** (Stage 2.8). It exists solely
so a lost `CreateGame` ack — or a retry after a server restart — can be
answered with a **semantically identical ack** (§8.8; Stage 2.8 replaced
the rev. 7 "byte-for-byte" wording). The plaintext token is **never**
stored in plaintext: verification always uses `invitation_token_hash`
(§9.6 hashing contract); the ciphertext column is decrypted only on the
§8.8 create-replay path, never for join verification, and never logged.
**Retention (normative — Stage 2.9, coordinated with §8.8):**
`invitation_token_encrypted` is retained **at least as long as the
corresponding `create_requests` idempotency record** (§7.6/§7.8:
records are retained with the game; finished games are retained
indefinitely). The ciphertext is **not nulled while semantic
`CreateGame` replay is still promised** (§8.8): the replay path
decrypts this column, so nulling it while the `create_requests` row
remains would make the promised replay unrecoverable. In the initial
release the ciphertext is retained for the life of the record and is
**never nulled** (a cleanup job is deferred, not required); any future
policy that introduces bounded idempotency retention must expire the
`create_requests` record, the encrypted recovery material, **and** the
semantic replay guarantee **together** (one coordinated expiry — §8.8
retention). Token **redemption** validity (§9.6: lifecycle-bound — the
token becomes invalid for joining once the game leaves
`WaitingForPlayers`) is **distinct** from acknowledgement-**recovery**
retention: lifecycle invalidation does not expire the `create_requests`
record or the ciphertext, and a future ciphertext expiry does not imply
idempotency-record expiry — the two retentions are coordinated
explicitly, never conflated. Key rotation (re-encrypting the column) is
deferred; the §8.8 envelope carries a
key-version byte precisely so future rotation does not require a schema
change — rotating the data key requires re-encrypting every non-nulled
row.

**§7.3d Transactional notification outbox (rev. 11 / §14A D-12 —
owner-approved 2026-12-19).** The notification intent is a **transactional
outbox**: `commit_transition` inserts the outbox row(s) for the transition
**inside the same transaction** as the transition state, the move rows, and
the `game_commands` record (§8.2 step 11). Consequences:

- **Atomicity (§8.5):** a committed transition always has its intent; a
  rolled-back transition never exposes an intent. The intent can never be
  visible without the state change, and the state change never exists
  without the intent.
- **Terminal transitions (AM-1):** a terminal move inserts **two rows in
  one transaction** — `(version = V, kind = 'event', MoveApplied payload)`
  then `(version = V, kind = 'snapshot', snapshot payload)` — so the
  terminal event is delivered before the authoritative snapshot at the same
  version (§6.4 ordering guarantee).
- **Creation (AM-3):** `create_game` inserts the version-0
  `GameCreatedEvent` row atomically with the creation transaction (§8.8).
  At commit **no subscription exists** for the new game (the creator's
  subscription is established on `RequestSync`, §6.3), so the eligible
  recipient set is empty and the row is marked dispatched **without
  delivery**; the creator receives the token only via the private
  `CommandAck::GameCreated`. The withdrawn version-zero broadcast proposal
  (§14B AM-3) leaves no text behind — version-zero semantics are unchanged
  (§6.1: `CreateGame` starts `version = 0`).
- **Delivery (P3-M3.2, transport-neutral; Round 56 corrected):** a worker
  claims the **head** undispatched row per game (`ORDER BY version ASC,
  (kind = 'snapshot')::int ASC, id ASC LIMIT 1 FOR UPDATE`), leases it with
  a fencing token (`claim_token`, returned by the claim `UPDATE`), **validates
  the token by read-back before any registry mutation or enqueue**, then
  recomputes the eligible recipient set **under the per-game lock**
  (`version > W_c` for each registered connection — claim-time membership is
  advisory only, and `W_c` is the connection's **delivered** watermark),
  registers a `Pending` pair-completion entry for **every** `c ∈ E` in the
  process-local `PairCompletionRegistry` (R60-1, rule 1 — a monotone merge, a
  no-op over an existing entry), pushes to each connection's channel, and
  awaits per-connection completions with no lock held, reading the pair
  aggregate for every captured `c ∈ E` from the registry (R60-1, rule 4 — an
  absent entry is terminal) and waiting on its `changed` notify while any
   aggregate is `Pending` using the **create-before-read** protocol (R61-1,
   corrected by R62-1/R62-2 against Tokio 1.54.2): **create** and pin a **fresh**
   `Notified` **before** the read, `enable()` only if the strategy also uses
   `notify_one()` (optional for `notify_waiters()`), `await` only while an
   aggregate is `Pending`, and **re-read after every wake-up** — `notify_waiters()`
   wakes only waiters whose future was **created** before the call and stores no
   permit otherwise, so notifying after every mutation is necessary but **not
   sufficient**. `record` is **merge-if-present, drop-if-absent** (R61-2), so a
   late report over a retired key creates **no** entry. Lock order
   `L_game` → registry mutex → channel mutex;
  the registry mutex is released before any `push`, and no lock is held across
  the enable, the read, or the `await`. The row is marked dispatched
  **only when every eligible recipient has reached a terminal outcome**
  (`Written` or `Disconnected`) **and none is `Failed`** — which is a **single**
  condition `N = ∅` under the lattice `Pending < Failed < Disconnected < Written`
  (**R63-2**), or when the eligible set is empty — followed by cleanup rule 6(a)
  — the marking worker removes that row's registry entries for all connections
  under `L_game` and notifies. **The barrier waits while any aggregate is
  non-terminal (`Pending` or `Failed`, R63-1); a `Failed` recipient does not end
  the wait** — it leaves the barrier in state 3, still waiting under IC-9, for an
  overlapping retry to merge `Written`/`Disconnected` into the same entry. If the
  wait bound expires (or no retry ever lifts the `Failed`), the row is left
  **undispatched** for reclaim with a recomputed recipient set, and the worker
  aborts **without marking**. Duplicates on retry are deduped by the client's
  version rules (§6.2, AM-2). A stale worker's mark fails on token/lease
  mismatch — no double mark; its **registry write and enqueue** are fenced
  separately by the pre-mutation token validation, because the enqueue precedes
  the mark. Head-only claim serializes same-version event-before-snapshot
  without `SKIP LOCKED` or cross-row locking. Full protocol:
  `plans/p3-m3.2-postgres-outbox.md` §3.1/§3.3/§6; the aggregation mechanism
  and its rejected durable variant: ADR-0005 §13.
- **Empty eligible set:** when every registered connection is covered
  (`W_c ≥ V`) or none is registered, the intent's information is already
  contained in the connections' snapshots (or no connection can need it);
  the row is marked dispatched without delivery. **No-loss proof:** every
  future registration captures a fresh snapshot at version ≥ V (§6.3), so
  nothing is lost for later subscribers either.
- **Non-claims:** durable intent does **not** guarantee client receipt;
  mark-dispatched means socket-write completion for **every eligible
  connection**, never client receipt-processing. The in-memory claim registry
  is **process-local** (single-instance, R13); all durable fencing is
  enforced in PostgreSQL, and the process-local lock additionally serializes
  registry mutation, recipient recomputation, enqueue, registration, and
  disconnect **within one process only** — no multi-instance ordering claim
  is made.
- **Payload:** versioned JSON envelope (`{"v":1, …}`) of the `ServerMessage`
  payload, following the `ack_payload` convention (§7.3b). **No payload
  contains a token** — the v0 row carries only `{ creator_player_id, color }`
  (§9.6). Version-0 rows are exclusively `GameCreatedEvent` (repository-
  enforced and tested; the `CHECK` above is necessary but not sufficient).
- **Retention (non-binding, deferred):** dispatched rows are retained with
  the game (§7.8); no pruning is required in the initial release.

### 7.4 Invariants and how they are enforced

| Invariant | Enforcement |
|---|---|
| `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL` | `CHECK ((lifecycle_state IN ('finished','archived')) = (result IS NOT NULL))` on `games` + transaction logic (§8.2 step 10); **OD-12**, §14C |
| Non-terminal states carry no result (`WaitingForPlayers`, `Ready`, `Active`) | same `CHECK` |
| Archival retains the result recorded at `Finished` — it never creates, clears, or changes a result | `CHECK` above (an `Archived` row without a result is rejected) + the post-finish rejection in §5.1; the archival transition writes `lifecycle_state` and `archived_at` only |
| Move indices unique & ordered per game | `UNIQUE (game_id, ply)`; `ply` allocated as `move_count + 1` under the game-row lock (§8.2 step 10) |
| Game version monotonic | compare-and-swap `UPDATE ... WHERE current_version = expected` (§8.2 step 11) |
| Seats unique; a player cannot hold both seats | `UNIQUE (game_id, color)`, `UNIQUE (game_id, player_id)` |
| Idempotency keys unique per game/player scope | `UNIQUE (game_id, player_id, command_id)` — a **DB constraint**, required because an app-level lookup alone is vulnerable to concurrent duplicates (§8.4) |
| CreateGame idempotency unique per creator scope | `create_requests` `UNIQUE (player_id, command_id)` — the creation-time counterpart of the per-game key; the serialization point for concurrent CreateGame retries (§8.8, Stage 2.7) |
| History ↔ version consistency | every accepted move command has a `game_moves` row and a `game_commands` row sharing the same `resulting_version`, inserted atomically in one transaction (§8.2 step 11) |
| Ack ↔ stored version consistency | every `game_commands` row's `ack_payload` ack reports `version == resulting_version` (accepted no-ops record the unchanged version); checked at write time by the sequence and at load time by the replay path (§7.3b, Stage 3.0, D-6) |
| Recorded rows are accepted commands only | the rev. 10 `game_commands` schema has no `outcome` column — ordinary rejections cannot be recorded; an accepted no-op is recorded with the unchanged `resulting_version` (§7.3c, D-7) |
| No plaintext token in any stored ack | `ack_payload` is written only for existing-game commands; `GameCreated` acks are reconstructed per §8.8 and never stored (§7.3b security invariant; P3-M3 acceptance test) |
| Payload hashes are raw 32-byte digests | `CHECK (octet_length(payload_hash) = 32)` on both `game_commands` and `create_requests` (§7.3a, D-10) |
| Pending draw offer: offerer is a seated player; the column pair is set/cleared atomically (rev. 4) | composite FK `games(id, pending_draw_offer_player_id) → game_players(game_id, player_id)` + pair `CHECK` (§7.3); set/cleared in the same transaction as the version bump and command record (§5.5 rule 10, ADR-0005 §12) |
| Notification intent is atomic with the transition (rev. 11, D-12) | outbox rows inserted in the **same transaction** as the transition and command record (§8.2 step 11, §7.3d); `UNIQUE (game_id, version, kind)` + `CHECK (version <> 0 OR kind = 'event')` + FK to `games` (§7.3); version-0 rows exclusively `GameCreatedEvent` (repository-enforced, tested) |
| One event row and one snapshot row per version at most | `UNIQUE (game_id, version, kind)` (§7.3) |
| Terminal event delivered before same-version snapshot (rev. 11, AM-1) | two rows inserted in one transaction (§5.1/§8.2 step 11); head-only claim ordering delivers the event row before the snapshot row becomes head (§7.3d); no `SKIP LOCKED`, no cross-row locking. **Per-connection (Round 56):** the snapshot row is not claimed until the event row is dispatched, and dispatch requires every eligible connection to be terminal (§7.3d) — so no connection can observe the snapshot before its event |
| No later snapshot written on a connection while an earlier terminal event for that connection is unresolved (Round 56, R57-1 corrected, Round 58 corrected, Round 59 corrected, Round 60 corrected, Round 61 corrected) | head-only claim + the corrected barrier (§7.3d) + the per-connection delivery contract (§6.4): each connection's queue is FIFO, owned by one process, and after a write failure the writer applies the row-identity drain-continuation rule (R59-2) — continuing only onto a same-row reclaim duplicate or a legitimate successor, and effectively halting only when the queue is empty. **At most one outstanding outbox message per (physical connection, game subscription) channel (R58-1, wording corrected by R59-1, bound corrected by R60-2)** — normal operation holds at most one outstanding message per channel; the concurrent-worker reclaim overlap adds **same-row duplicates with no finite maximum** (the count equals the attempts made while prior attempts are outstanding; unbounded in the worst case); the barrier aggregates per `(row, connection)` (R59-3) through the shared `PairCompletionRegistry` (R60-1) using the **create-before-read** wake-up protocol (R61-1, corrected by R62-1/R62-2 against Tokio 1.54.2) and **merge-if-present / drop-if-absent** entry retirement (R61-2), so no later snapshot overtakes an unresolved event **regardless of the duplicate count** — the ordering argument is bound-independent, resting on head-only claim, exactly-once resolution, and a monotone order-independent merge |
| Disconnected is terminal only for an actual physical disconnect (Round 58, R58-2) | the connection lifecycle removes the connection under `L_game` and resolves every queued and in-flight handle exactly once `Disconnected`; an unexpected writer cancellation/panic while registered resolves the in-flight handle `Failed` (non-terminal, blocks the mark) until lifecycle cleanup |
| No stale snapshot replaces newer state (rev. 11, AM-2) | client contract §6.2: snapshot with `version < last_applied_version` is discarded |
| No plaintext token in any outbox payload | payloads are versioned JSON of the `ServerMessage` payload (§7.3d); the v0 row carries only `{ creator_player_id, color }` (§9.6) |

### 7.5 Move history and deterministic reconstruction

- The **authoritative** move record is the ordered `game_moves` UCI list
  plus `initial_fen`. **SAN is derived** (regenerated via chess-core for
  display) and is **never** an input to reconstruction.
- **Reconstruction** is deterministic: `ChessGame::reconstruct_from_fen(
  initial_fen)` then apply each UCI in `ply` order through chess-core. The
  rebuilt aggregate (position, `GameHistory`, halfmove clock, draw flags)
  must equal the state the snapshot reports at `current_version`. This is
  the recovery path (§7.7) and the basis for snapshot verification.
- The **pending draw offer is not replayed** from moves — it is application
  state reconstructed directly from the durable `games` columns
  (`pending_draw_offer_player_id` + `pending_draw_offer_created_at_version`,
  rev. 4 / ADR-0005 §12). The rebuilt record's `pending_draw_offer` must equal
  the snapshot's at `current_version`; both derive from the same durable row,
  so they agree before and after a restart (§5.5 rule 10, §6.2).

### 7.6 Command-record retention and pruning

- `game_commands` records are **retained alongside the game**. Finished
  games are **retained indefinitely**; there is **no silent auto-deletion**
  (§7.8).
- **Pruning is deferred.** If pruning is ever introduced it **must not**
  remove records within the supported retry window. The retry window is:
  a client may retry an unacknowledged command indefinitely; therefore a
  command record may only be pruned after it is acknowledged **and** the
  game is archived — and archival is deferred, so in the initial release
  **all command records are retained**. This keeps idempotency intact
  across the entire lifetime of a game.

### 7.7 File adapter behavior (dev/test only)

- **Layout:** one JSON document per game at `<data>/games/<game_id>.json`
  containing the game record, players, ordered moves, command records
  (including `ack_payload` envelopes — §7.3b), and the token hash +
  encrypted envelope; a **CreateGame idempotency index** at
  `<data>/create_requests/<player_id>/<command_id>.json` mirroring the
  `create_requests` row (`player_id`, `command_id`, `payload_hash` as
  lowercase hex of the 32-byte digest, `game_id`, `created_at` — Stage 3.0,
  D-8); plus `<data>/_meta/format` (layout version + provider id). Both
  UUID path components must be canonical lowercase-hyphenated form; a
  loader encountering a non-conforming component rejects the entry under
  the corruption rules below, never interprets it.
- **Pending draw offer (rev. 4 / ADR-0005 §12).** The game document carries
  the durable pending draw offer — `pending_draw_offer_player_id` +
  `pending_draw_offer_created_at_version` (both present or both absent, the
  pair `CHECK`) — mirroring the `games` columns. There is **no real FK**, so
  the **offerer-is-seated** invariant is enforced in the transactional write
  path (§8.6/§8.7 mutex critical section) and checked on load under the
  corruption rules below; a document that violates it is quarantined. The
  offer is set/cleared atomically with the version bump and command record,
  and reconstructed identically on restart recovery (§7.5).
- **CreateGame idempotency and crash safety (Stage 3.0, D-8).** The
  file adapter mirrors §8.8 **without assuming multi-file atomicity**.
  Creation runs under a process-local per-`(player_id, command_id)` mutex
  in this order: (1) **index lookup** — found with the same `payload_hash`
  ⇒ the §8.8 semantic-replay path (index entry → game document → decrypt
  the envelope with the reconstructed AAD and §8.8 consistency checks);
  found with a different `payload_hash` ⇒ `DUPLICATE_COMMAND`; (2) generate
  `game_id` + token and compute the digest and envelope in memory; (3)
  atomically write the **game document** (the atomic replacement above);
  (4) atomically write the **index entry**; (5) ack **only after both
  writes** are durable ("durable before visible", §8.5). The index is
  written **after** the game document, so a committed index entry always
  references a present game document. A crash between (3) and (4) leaves an
  **orphan game document** — a game whose `game_id` appears in no index
  entry — unreachable by any client (no ack was delivered, no `game_id` was
  shared); restart recovery **quarantines** orphan game documents (the
  corruption policy below: byte-for-byte preserved, structured report,
  never repaired). Index entries are **never deleted** (indefinite
  retention, §7.6/§7.8). The encrypted envelope stays in the game document
  (mirroring `games.invitation_token_encrypted`); **no plaintext token is
  ever written**, and the same §8.8 key rules (externally provisioned,
  stable across restarts, fail closed when missing/invalid) apply.
- **Atomic replacement:** write to a temp file → `fsync`(file) → `rename`
  over the target → `fsync`(parent dir) (POSIX; the Windows equivalent and
  its caveats are documented in ADR-0005 rev. 4). Rename is atomic on both
  platforms; explicit directory-entry durability is POSIX-only.
- **Read-modify-write serialization:** every mutating command's **entire**
  read-modify-write operation is serialized under the **process-local
  per-game keyed mutex (or equivalent)** of §8.6/§8.7 — the file adapter's
  counterpart of the PostgreSQL row lock. The critical section covers, in
  order: (1) loading the current game document; (2) idempotency lookup
  (§8.2 steps 2 and 5); (3) membership and lifecycle validation; (4)
  expected-version validation (§8.2 step 9); (5) candidate-transition
  computation; (6) the atomic replacement above; (7) updating visible
  in-memory state and publishing events **only after the replacement
  succeeds** (the file-adapter form of "durable before visible", §8.5).
  The atomic rename guarantees **file visibility** — readers see the old or
  the new document, never a partial — **not command serialization**:
  serialization comes solely from the mutex. The mutex provides **no
  PostgreSQL transaction semantics and no cross-process guarantee**
  (single-process limitation below); it serializes within one server
  process only.
- **Corruption detection:** on load, validate the format-version header,
  strict-parse the JSON, and check structural invariants (seat uniqueness,
  ply uniqueness/contiguity, version consistency, `result` non-`NULL` exactly
  when the lifecycle is `Finished` or `Archived` (OD-12, §14C),
  pending-offer pair set/cleared together and offerer seated — rev. 4).
- **Recovery on corruption:** load **fails**, the file is **preserved
  byte-for-byte**, the game is **quarantined** (no session created), and a
  structured report (game id, path, failing check, expected-vs-actual) is
  logged. Recovery code **never** truncates, rewrites, renames-away, or
  silently repairs; resuming requires explicit operator action. (This
  carries forward the rev. 2 preservation policy in simplified form — the
  CRC-framing/class-A-B-C log machinery is superseded by whole-document
  atomic replacement.)
- **Single-process limitation:** no cross-process locking — the per-game
  keyed mutex above serializes within one server process only; two server
  processes sharing a data directory have undefined behavior. Documented,
  not mitigated.
- **Restart recovery:** on boot, load games with non-terminal state (the
  repository's `load_active_games`, §7.2) and reconstruct each via §7.5 —
  including the durable pending draw offer (§7.5, rev. 4), which is restored
  identically from the document's columns. The §8.8 create-replay path works
  across restart through the index
  (D-8): `create_requests` entry → game document → decrypt the envelope;
  missing/invalid key ⇒ fail closed (§8.8 key lifecycle).

### 7.8 Game retention

Finished games are retained **indefinitely** — owner-approved decision #3
(§14, 2026-12-14): **no automatic archival or deletion**; manual archival
only later if operational evidence justifies it. Associated
`create_requests` records and the recovery-only
`games.invitation_token_encrypted` ciphertext are retained with the game
on the same terms (Stage 2.9): no cleanup nulls the ciphertext while its
idempotency record is retained, and the semantic `CreateGame` replay
guarantee (§8.8) survives for the life of the record (§7.3 retention). Archival
(`Finished → Archived`) is an operational transition that exists in the
lifecycle but is **not automated** in the initial release; when automation is
added it must respect §7.6 (no pruning within the retry window) and the
owner-approval gate. Archival **retains** the result recorded at `Finished`
and never creates, clears, or changes a result (**OD-12**, §14C), so a
retained row remains self-consistent with the §7.4 `CHECK`.

---

## 8. Transactions, optimistic concurrency, and idempotency

### 8.1 Command fields

Every mutating command carries:

- `command_id` (UUID, client-generated, unique per player per game) — the
  **idempotency key**, scoped by `UNIQUE (game_id, player_id, command_id)`.
  **CreateGame is the exception (Stage 2.7):** no `game_id` exists when the
  command is first received, so its key scope is
  `UNIQUE (player_id, command_id)` in the separate `create_requests`
  record (§7.3, §8.8).
- `expected_version` — the client's last-known authoritative version.
  `CreateGame` carries none (§4.2).
- A canonical **payload hash** (SHA-256) computed server-side from the
  command's semantic content, stored in `game_commands.payload_hash`
  (or `create_requests.payload_hash` for CreateGame) for duplicate
  detection (§8.2 steps 3, 5; §8.8).

### 8.2 Transaction sequence (normative — every mutating command)

```text
 1. BEGIN transaction
 2. Idempotency lookup (early fast path):
    SELECT game_commands WHERE (game_id, player_id, command_id)
 3.   ├─ found, same payload_hash  ⇒ return the STORED result (idempotent replay); COMMIT; stop
 3.   └─ found, different payload_hash ⇒ reject DUPLICATE_COMMAND; COMMIT; stop
 4. Lock the game row: SELECT ... FOR UPDATE
    (all state-dependent checks below read this locked, up-to-date row)
 5. REPEAT the idempotency lookup (post-lock — a concurrent identical
    command may have committed between steps 2 and 4):
 5.   ├─ found, same payload_hash  ⇒ return the STORED result (idempotent replay); COMMIT; stop
 5.   └─ found, different payload_hash ⇒ reject DUPLICATE_COMMAND; COMMIT; stop
 6. Membership/authorization: player is a seated member of the game (§9.4)
 7. Lifecycle preconditions (e.g. Active for moves; Ready for start)
 8. (move/claim) legality & application-state validation via chess-core / §5
 9. Expected-version check: expected_version == games.current_version?
    (reads the locked row)
10. Compute candidate transition (unpublished) from the locked current
    state: allocate ply/version, build new state
 11. Persist atomically in ONE transaction:
       - UPDATE games SET current_version = current_version + 1, ...
         WHERE id = $1 AND current_version = $expected   (compare-and-swap)
       - INSERT game_moves / game_players / lifecycle change as applicable
       - set/clear the pending draw offer columns atomically with the version
         bump for offer/cancel/accept/decline/move-clears/termination
         transitions (rev. 4 / ADR-0005 §12); offerer must be seated (§7.4)
        - INSERT game_commands (payload_hash, resulting_version, ack_payload
          — §7.3b; the recorded row is an ACCEPTED/PROCESSED command only,
          §7.3c; `GameCreated` is never recorded here)
        - INSERT notification_outbox row(s) — the notification intent as
          transactional outbox rows (§7.3d; rev. 11 / D-12):
          non-terminal transition ⇒ one row (version = V, kind = 'event');
          terminal transition ⇒ TWO rows in this same transaction —
          (version = V, kind = 'event', MoveApplied) then
          (version = V, kind = 'snapshot', snapshot) — strict ordering
          (AM-1, §6.4/§7.3d)
  12. COMMIT
  13. ONLY after commit: update in-memory state (§6.3/§6.4); the committed
      notification intent is delivered by the outbox worker (§7.3d) — never
      inside the transaction, never before commit
```

(P3-M3: this sequence runs as a single **READ COMMITTED** transaction —
§8.4 specifies the isolation level, deadlock/serialization retries, and
unique-constraint recovery. P3-M2 maps step 4 to a process-local
per-game keyed mutex instead of a PostgreSQL row lock — §8.6/§8.7. The
repository owns the **entire** sequence inside one transaction, with all
state-dependent checks evaluated against the locked row (§7.2, §14A D-9).)

**Stored results (Stage 3.0).** The "STORED result" returned by steps 3/5
is reconstructed from durable state: for commands of an existing game, from
the `game_commands` row's `ack_payload` (§7.3b — strict decode, version
cross-check, fail closed on any violation); for `CreateGame`, per §8.8
(`create_requests` + decrypted `games.invitation_token_encrypted`). No ack
is returned from anything else, and no rejection is ever replayed from a
stored row (§7.3c).

**CreateGame exception (Stage 2.7):** the sequence above governs commands
for an *existing* game. `CreateGame` cannot use it — no `game_id` exists
before creation, so steps 2/5 have no `game_commands` row to look up and
step 4 has no row to lock. Its idempotency and transaction sequence are
specified separately in **§8.8**; the ack-contract guarantees (exactly one
ack, `command_id`, stored-ack replay, §4.4) are identical.

Steps 2–3 make replays idempotent on the fast path — the lookup reads
`game_commands`, not game state, so it stays ahead of the lock and keeps the
replay path cheap. Step 4 locks the game row **before** any state-dependent
check, so steps 6–9 are evaluated against the locked, up-to-date row and can
never authorize against a stale snapshot; the step-9 expected-version check
reads that same locked row. Step 5 **repeats the idempotency lookup after
the lock**: a concurrent identical command may have committed between steps
2 and 4, and without the re-lookup the late retry would fail the
expected-version check and return `STALE_VERSION` instead of replaying the
stored result (§8.4). Step 10 computes the candidate transition from the
locked current state. Step 11 makes the transition, move history, version
bump, command result, and notification intent **atomic**; its compare-and-
swap is a defensive persistence safeguard against unexpected concurrent
modification of the game row (§8.3) — zero rows affected ⇒
`STALE_VERSION`, rollback — even though the step-4 lock already serializes
per-game commands, and the `UNIQUE (game_id, player_id, command_id)`
constraint remains the final backstop against concurrent duplicate insertion
(§8.4). Step 13 enforces "durable before visible": in-memory state and
publication happen only after the commit (§8.5).

### 8.3 How invariants are protected

| Invariant | Mechanism |
|---|---|
| Lifecycle/seat/application-state checks can't authorize stale transitions | Game row locked (`SELECT ... FOR UPDATE`, step 4) **before** the membership/lifecycle/legality/expected-version checks (steps 6–9), so the checks read the locked, current row and can never authorize against a stale snapshot. Once the serialization point is held, the **step-9 expected-version check against the locked row is the normal stale-command rejection mechanism** (`STALE_VERSION`). The step-11 version compare-and-swap is a **defensive persistence safeguard** against unexpected concurrent modification of the game row — it should never fire while the serialization mechanism is in place, and a **zero-row CAS result is not the normal concurrency-loser path** under the prescribed locking sequence. |
| Monotonic version | Accepted transitions are serialized (row lock in P3-M3; per-game keyed mutex in P3-M2 and the file adapter) and each bumps the version by exactly 1 from the locked row's current value; the step-11 CAS `WHERE current_version = expected` defends monotonic progression against unexpected concurrent modification — zero rows affected ⇒ `STALE_VERSION`, rollback (defensive path; the normal stale rejection is step 9). |
| Unique seats / one player per seat | DB unique constraints (§7.4). |
| Idempotency | DB unique constraint + step-2 early lookup + **step-5 post-lock re-lookup** — the re-lookup makes concurrent identical retries replay-safe instead of `STALE_VERSION` (§8.4); the constraint is the final backstop against concurrent duplicate insertion. |
| History ↔ version | single transaction inserts the move row and the version bump together (step 11). |
| `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL` (OD-12) | `CHECK` constraint + step-10 logic (the candidate transition is computed from the locked state; result and lifecycle persist atomically with it, and an archival transition preserves the recorded result rather than clearing it). |

### 8.4 Concurrency analysis (why app-level checks alone are insufficient)

An app-level "look up the command id, then insert" sequence is **vulnerable
to concurrent duplicates**: two in-flight retries can both pass the lookup
before either inserts. Two mechanisms are therefore normative:

1. **Post-lock re-lookup (steps 4–5).** The early lookup (step 2) is a fast
   path only: a concurrent identical command can commit between the lookup
   and the row lock (step 4). After acquiring the lock, the sequence repeats
   the lookup (step 5) against committed state, so the late retry sees the
   stored result and **replays it — it does not fail the expected-version
   check with `STALE_VERSION`**. Without the re-lookup the following race
   would break idempotency: requests A and B carry the same
   `(game_id, player_id, command_id)` and payload; both miss the step-2
   lookup; A commits (version advances); B then acquires the lock, its
   `expected_version` no longer matches, and B returns `STALE_VERSION`
   instead of replaying A's stored result.
2. **DB unique constraint (defensive backstop).**
   `UNIQUE (game_id, player_id, command_id)` is mandatory — the final
   safeguard against concurrent duplicate insertion. With the per-game row
   lock in place, the step-5 re-lookup is the **expected** duplicate-retry
   path and a constraint violation should not occur in normal operation;
   the constraint remains a defensive database safeguard. PostgreSQL
   **aborts the entire transaction** on an unhandled unique-constraint
   violation (SQLSTATE `23505`): from that point no further statement —
   including an ordinary `SELECT` — may execute until the transaction
   ends. The normative recovery is therefore: **roll back the aborted
   transaction and re-run the §8.2 sequence in a fresh transaction**,
   whose step-2 idempotency lookup now finds the committed row and
   returns the stored result (same payload) or `DUPLICATE_COMMAND`
   (different payload). (An explicit savepoint strategy —
   `ROLLBACK TO SAVEPOINT` taken before the insert block — is a valid
   alternative; the fresh-transaction form is chosen because it is harder
   to get wrong.) No acknowledgement or publication occurs for an
   uncommitted transition (§8.5).

Conflicting-payload handling is unchanged and terminal: the same idempotency
key with a **different** payload is rejected `DUPLICATE_COMMAND` at either
lookup (step 3 or step 5), never silently replayed. Likewise,
lifecycle/seat checks must run against the **locked** row inside the
transaction, not against a pre-read copy.

**Isolation level (P3-M3, normative).** The PostgreSQL transaction runs
at **READ COMMITTED** — the PostgreSQL default, and the level the
re-lookup design depends on. Under READ COMMITTED every statement
receives a fresh snapshot, and `SELECT ... FOR UPDATE` (step 4) re-reads
the locked row at its latest committed version once the lock wait ends —
so a command committed by a concurrent transaction **while this
transaction was waiting for the row lock** is visible to the step-5
lookup. The re-lookup is **not** claimed to behave identically under
other isolation levels: under REPEATABLE READ the transaction snapshot is
fixed at transaction start and the concurrent row would remain invisible
to step 5; under SERIALIZABLE the conflict aborts the transaction instead.
P3-M3 does not use them for `commit_transition`.

**Deadlocks and serialization failures.** PostgreSQL resolves deadlocks
(`40P01`) and serialization failures (`40001`) by aborting one of the
conflicting transactions. The adapter retries the **entire §8.2 sequence
in a fresh transaction**, preserving the original `command_id` and
payload — the retry is idempotent by construction, so any duplicate that
committed meanwhile is resolved by the step-2/step-5 lookups or,
defensively, by the unique constraint and its rollback-and-retry recovery
above. Retries are bounded; exhaustion maps to `INTERNAL_ERROR`
(retryable, §8.5). An uncommitted transition is never acknowledged or
published (§8.5).

### 8.5 Failure behavior (normative)

If the transaction fails (constraint violation, CAS miss, persistence error):

- **No broadcast** of the event.
- **No accepted ack** — the client gets `Error` (`STALE_VERSION`,
  `DUPLICATE_COMMAND`, or `INTERNAL_ERROR`).
- In-memory state is **not** advanced (step 13 never runs).
- The failure is **recoverable**: the client may retry (same `command_id`
  for `INTERNAL_ERROR`; a fresh `expected_version` after a `RequestSync` for
  `STALE_VERSION`).
- A persistence/internal failure is `INTERNAL_ERROR` (retryable), logged and
  alertable; it is never surfaced as a client fault.

### 8.6 Concurrency mechanisms; no distributed locks

The initial release uses **no distributed locks**: no Redis-based locking,
no game-ownership leases, no cross-process lock services (§11 documents
the future seams). Per-game serialization uses one mechanism per
implementation, standing at the contract's serialization point (§8.2 step
4 — "lock the game row"):

- **P3-M2 (in-memory):** a process-local **per-game keyed mutex (or
  equivalent)** inside the `GameRegistry` (§8.7). A keyed mutex is **not**
  a PostgreSQL row lock: it serializes one game's commands within a
  single process and provides no cross-process guarantee.
- **P3-M3 (PostgreSQL):** a SQL transaction with a `SELECT ... FOR UPDATE`
  game-row lock, plus version compare-and-swap and `UNIQUE` constraints
  (§8.4, §8.7).

Both implementations preserve the §8.2 step ordering; they differ only in
the mechanism standing at step 4.

### 8.7 In-memory vs PostgreSQL concurrency (P3-M2 vs P3-M3)

The §8.2 sequence is the **normative contract**. Its requirements split
into two classes:

**Behavioral invariants (both implementations, appropriate to their
persistence guarantees):**

- Logical per-game command ordering — one mutating command in flight per
  game at a time.
- Idempotent replay: the same `(game_id, player_id, command_id)` with the
  same payload returns the stored result; a different payload ⇒
  `DUPLICATE_COMMAND` — including under **concurrent identical retries**
  (the step-5 re-lookup, applied after whichever serialization mechanism
  the implementation uses).
- Expected-version check against the latest committed state; monotonic
  version.
- Durable-before-publish: a command is acknowledged and published only
  after its transition is durably recorded, per the implementation's
  persistence guarantee.

**PostgreSQL-specific mechanisms (P3-M3 only):** SQL transactions;
`SELECT ... FOR UPDATE` row lock; compare-and-swap
`UPDATE ... WHERE current_version = expected`; `UNIQUE` constraints;
atomic multi-table commit.

**P3-M2 (in-memory application foundation)** provides serialization with a
**per-game keyed mutex (or equivalent)** inside the `GameRegistry`,
standing at the §8.2 step-4 serialization point (§8.6); the mutex is **not
a PostgreSQL row lock**. The §8.2 check ordering (steps 2–9) runs inside
the critical section, and the step-5 re-lookup applies to the in-memory
command store. P3-M2 does **not** implement PostgreSQL locking or durable
persistence — "durable" there means recorded in the authoritative
in-memory state before acknowledgment and publication, with no guarantee
beyond process lifetime.

**P3-M3 (PostgreSQL persistence)** implements the full SQL form above; the
file adapter (dev/test) follows the same contract via whole-document atomic
replacement, with its read-modify-write cycle serialized by the same
per-game keyed mutex (§7.7) — no PostgreSQL transaction or cross-process
semantics.

Both implementations must satisfy the same observable command, version,
idempotency, and durable-before-publish semantics appropriate to their
persistence guarantees (§12 Concurrency row).

### 8.8 CreateGame idempotency and ack recovery (normative — Stage 2.7; envelope + key lifecycle + semantic replay: Stage 2.8)

`CreateGame` is the one mutating command that cannot use the §8.2
sequence: it generates the `game_id` itself, so no `game_commands` row or
game row exists to look up, lock, or compare versions against — yet the
§4.4 ack contract still requires that a same-command retry replay an ack
**semantically identical** to the original (Stage 2.8: replacing the
rev. 7 "byte-for-byte" wording), including the plaintext `invitation_token`
that only exists in the ack. This section specifies the complete path.

**Rev. 4 amendments (owner-approved 2026-12-16 — ADR-0005 §11).** The
**repository** owns generation of **both** the new `GameId` **and** the
invitation token: `CreateGameRequest` carries **neither** (no caller-supplied
token, hash, or `game_id`), and `create_game` returns
`CreatedGame { record: GameRecord, invitation_token: InvitationToken }`
instead of a bare `GameRecord` (§7.2). The repository owns the whole
creation transaction — idempotency lookup, ID + token generation, the §9.6
digest + §8.8 envelope, the `games` row + creator seat + `create_requests`
record, and original-result recovery. A same-key/same-payload retry returns
the **original** `game_id` **and the original token value** — before and
after a restart — recovered from the §8.8 envelope; the **registry** maps
`CreatedGame` → `CommandAck::GameCreated` (the repository API does not depend
on `registry::CommandAck`). The cryptographic contract (envelope layout, AAD,
key lifecycle, hash-only verification) is **unchanged**; only the API boundary
and generation ownership change. The §14A D-5 "hash-only" boundary governs
**stored** values — the plaintext token lives only in transient memory (the
`CreatedGame` result and the reconstructed ack), never persisted, logged, or
echoed (§9.6).

**Key and storage shape.** The idempotency key is
`UNIQUE (player_id, command_id)` over a dedicated **`create_requests`**
record (§7.3): `player_id` comes from the authenticated principal (§9.4 —
never from the command payload), `command_id` from the client. The record
stores the canonical `payload_hash`, the generated `game_id`, and a
timestamp. Token recovery uses the second storage element,
**`games.invitation_token_encrypted`** (§7.3): an AES-256-GCM encryption
envelope of the raw token under a **single server-managed data key** held
in server configuration (environment/secret store — never in the database,
never in logs, never derived from game state). The **hash-only verification
contract is unchanged**: `JoinGame` verification and every security
comparison use `invitation_token_hash` only (§9.6); the ciphertext column
is *recovery-only* — decrypted exclusively on this section's replay path,
never for join verification, never logged, never included in any
snapshot/event. Plaintext is never stored; a ciphertext under a key the
database does not hold is not a plaintext store.

**Encryption envelope (normative — Stage 2.8).** `invitation_token_encrypted`
is a single `BYTEA` value with the exact binary layout, in order:

```text
byte  0        : key_version   (1 byte,  uint8)  — selects the data key (§8.8 key lifecycle; 0x01 for the initial single key)
bytes 1..12    : nonce         (12 bytes = 96 bits) — fresh per encryption, from a CSPRNG; never reused under the same key
bytes 13..44   : ciphertext    (32 bytes)        — AES-256-GCM output over the raw 32 token bytes (GCM is a stream mode: ciphertext length = plaintext length)
bytes 45..60   : tag           (16 bytes = 128 bits) — the GCM authentication tag, appended last
```

Total stored length: **61 bytes**. Rules:

- **Cipher:** AES-256-GCM with a **256-bit** key (the configured data key).
- **Nonce:** **96 bits**, generated per encryption by a cryptographically
  secure random generator; the (key, nonce) pair is **never reused** —
  GCM nonce reuse is a catastrophic failure mode, and a fresh CSPRNG
  nonce per create makes reuse infeasible at this scale.
- **Tag:** the **128-bit** GCM authentication tag, stored in the envelope
  (not truncated, not omitted); decryption **must** verify it and fail
  closed on mismatch (treated as a recovery error, never as a fallback to
  re-issuance).
- **AAD (associated authenticated data):** the encryption is bound to
  stable row metadata so a ciphertext cannot be moved between rows or
  replayed under swapped identifiers. The AAD is the UTF-8 serialization
  `game_id || 0x1F || creator_player_id || 0x1F || command_id || 0x1F ||
  key_version_byte` (UUIDs in canonical lowercase-hyphenated form; `0x1F`
  = ASCII unit separator, which cannot appear in any of the three
  values). The AAD is **not stored** in the envelope — it is
  reconstructed at decryption time (creator-identity source and
  consistency checks: next bullet, Stage 2.9) and passed to GCM as
  additional authenticated data. A tag-verification failure therefore
  also detects metadata substitution.
- **AAD creator-identity reconstruction (normative — Stage 2.9):** the
  `creator_player_id` field is reconstructed from the **matched
  `create_requests` row's `player_id`** — the authenticated principal
  recorded at creation time (key and storage shape, above) — **not** from
  `game_players`: the `game_players` schema carries **no creator marker**,
  so once both seats are occupied the creator cannot be reliably
  identified from that table alone. Before decrypting, the recovery path
  must verify, and **fail closed** (recovery error, never re-issuance —
  tag-rule above) on any violation:
  1. `create_requests.game_id` equals the `games.id` of the row whose
     envelope is being decrypted;
  2. the matched `create_requests` row's `command_id` is the replayed
     request's idempotency key (the AAD's `command_id` field is this
     stored value);
  3. `create_requests.player_id` matches a `game_players` membership for
     the referenced game (the creator holds a seat there);
  4. the envelope has the exact 61-byte layout and its key-version byte
     selects a provisioned key.
  Missing or inconsistent metadata ⇒ recovery fails closed. The
  reconstructed AAD must be **byte-for-byte identical** to the AAD used
  at encryption time (same field order, canonical lowercase-hyphenated
  UUID form, `0x1F` separators, key-version byte); any deviation fails
  tag verification. No creator marker or new column is added to
  `game_players` for this purpose.
- **Key identifier:** the envelope carries a **1-byte key version** as its
  first byte (no separate key-ID field). The version selects which
  provisioned key decrypts the envelope; the initial release has exactly
  one key, version `0x01`. This is what makes future key rotation a
  re-encryption + version-bump operation rather than a schema change.

**Key lifecycle (normative — Stage 2.8).**

- **Provisioning:** the data key is **externally provisioned** through
  server configuration or a secret-management facility. It is never
  derived from game state, never generated by the application from
  request data, and never stored in the application database or logs.
- **Restart stability:** the **same key must remain available across
  process restarts** so durable ack recovery works. The server **never
  silently generates a replacement key at startup** — a fresh key would
  make every existing envelope undecryptable while appearing to work.
- **Fail closed:** when the durable recovery feature is enabled and the
  key configuration is **missing or invalid** (wrong length, unreadable
  secret), the server **fails closed**: `CreateGame` and the §8.8 replay
  path refuse to run (configuration error), rather than proceeding with a
  substitute key or degrading to a non-recoverable mode silently. At
  P3-M2 (in-memory, no durable recovery) no key is required; the key
  requirement attaches with P3-M3's durable store.
- **Backup and recovery:** the key is an operational secret with the same
  handling class as the §9.2 signing material: it must be backed up
  through the secret-management facility (or an equivalent controlled
  backup), and its loss has a bounded, documented consequence — unreplayed
  create acks become unrecoverable (the games themselves, their hashes,
  and join verification are unaffected). Backup/restore procedures are an
  operator responsibility recorded at P3-M3 deployment, not an application
  feature.
- **Rotation:** deferred (the initial release has one key). The envelope
  does **not** make rotation impossible: the key-version byte plus
  re-encryption of non-nulled rows is the documented rotation path
  (§7.3). Rotation is a future operational task, not a P3-M2/P3-M3
  requirement.
- **Honest security boundary:** AES-GCM protects the token **at rest in
  the database** against a database-only leak. It does **not** claim to
  protect against compromise of **both** the database **and** the
  configured key — an attacker holding both can decrypt every envelope.
  The blast radius remains bounded by the token's own properties
  (single-use, lifecycle-bound, revocable by cancelling the game, §9.6);
  this limit is stated so the design is not oversold. Deployment context:
  **single-instance** at the P3-M2/P3-M3 boundary (one server process,
  one key file/secret) — multi-instance key distribution is out of scope
  and would not change the envelope.

**Transaction sequence (P3-M3 form; P3-M2 mirrors it in memory):**

```text
 1. BEGIN transaction
 2. Idempotency lookup: SELECT create_requests WHERE (player_id, command_id)
  3.   ├─ found, same payload_hash ⇒
  3.   │    load the game row by create_requests.game_id;
  3.   │    decrypt games.invitation_token_encrypted (verify tag + AAD);
  3.   │    return the reconstructed ack GameCreated { command_id,
  3.   │    version = 0, game_id, invitation_token } — semantically
  3.   │    identical to the original (§8.8 acknowledgement behavior);
  3.   │    COMMIT; stop
 3.   └─ found, different payload_hash ⇒ reject DUPLICATE_COMMAND; COMMIT; stop
 4. (no game-row lock exists yet — create_requests is the serialization
     point; the UNIQUE (player_id, command_id) constraint serializes
     concurrent identical creates)
 5. Generate game_id; generate the token (32 CSPRNG bytes, §9.6);
    compute the payload hash, the token digest, and the ciphertext — all
    in memory, before any write
 6. INSERT games (lifecycle_state = 'waiting_for_players',
     current_version = 0, result NULL, invitation_token_hash,
     invitation_token_encrypted) + INSERT game_players (creator seat,
     chosen color) + INSERT create_requests + INSERT
     notification_outbox (version = 0, kind = 'event', GameCreatedEvent
     payload — { creator_player_id, color }, no token; §7.3d) — atomically,
     one transaction
 7. COMMIT
 8. ONLY after commit: publish GameCreated (event, §14A D-2) and ack the
    creator's connection (§4.4; "durable before visible", §8.5)
```

**Version-zero outbox row (rev. 11 / §14B AM-3 — approved 2026-12-19).**
The creation transaction inserts the version-0 `GameCreatedEvent` outbox
row atomically (§7.3d). At commit **no subscription exists** for the new
game — the creator's subscription is established on `RequestSync` (§6.3) —
so the eligible recipient set is empty and the row is marked dispatched
**without delivery**. The creator receives the token **only** via the
private `CommandAck::GameCreated` (§4.4/§8.8); the broadcast path never
carries the token (§9.6). The withdrawn version-zero broadcast delivery
proposal (AM-3) is recorded in §14B; version-zero semantics are unchanged
(§6.1: `CreateGame` starts `version = 0`; the `CHECK (version <> 0 OR kind
= 'event')` admits exactly this row).

**Concurrent identical CreateGame.** Two in-flight retries of the same
`(player_id, command_id)` + payload: one transaction commits; the other
hits PostgreSQL `23505` on `create_requests` UNIQUE, aborts, and follows
the §8.4 recovery — rollback + fresh transaction, whose step-2 lookup now
finds the committed record and **replays the stored ack** (never a second
game, never a second token). Concurrent *different*-payload requests from
the same creator with the same `command_id` are rejected
`DUPLICATE_COMMAND`. The per-game keyed mutex of §8.6 does **not** apply
here (there is no game yet); the in-memory P3-M2 implementation serializes
on the `create_requests` map keyed by `(player_id, command_id)` and
mirrors the same 23505-recovery behavior with a map-insert conflict.

**File-adapter form (P3-M3, §7.7, Stage 3.0 D-8).** The file adapter
mirrors this section without multi-file atomicity assumptions: the
`create_requests` serialization point is the index entry at
`<data>/create_requests/<player_id>/<command_id>.json`, guarded by a
process-local per-`(player_id, command_id)` mutex; the ordered writes
(game document, then index entry) leave a crash-consistent state in which a
committed index entry always references a present game document and an
interrupted creation leaves only an unreachable orphan document (quarantined
on restart, never repaired). The §8.8 envelope, AAD reconstruction,
consistency checks, key lifecycle, and semantic-replay contract are
**identical** — the adapter reuses the same encrypted envelope and never
stores plaintext.

**Token issuance guarantee.** A token is issued **exactly once** per game:
step 5 runs only on the no-record path, step 6 commits the game and the
create record atomically, and any later request with the same key takes
the step-3 replay path. A retry after a **server restart** finds the
durable `create_requests` + `games` rows (the in-memory dev/test store
does not survive restarts — restart recovery of create replays is a
P3-M3/durable-store property, tested per roadmap P3-M3), returns the
**original `game_id`**, and recovers the **original token** by decrypting
the ciphertext column.

**Acknowledgement behavior — semantic replay (normative — Stage 2.8).**
The replayed ack is **semantically identical** to the original: same
`command_id`, same `version = 0` (the creation version), same `game_id`,
and the same `invitation_token` **value** (the original token string,
recovered by decryption — never regenerated, never rotated on retry).
This is **not** a wire-byte guarantee: the ack is *reconstructed* from
durable state (`create_requests` + `games`), not stored as serialized
Protobuf, so identical serialized bytes are neither required nor
guaranteed (Protobuf serialization is not byte-stable across runs, and
the outer `ServerMessage.request_id` **must reflect the current request's**
correlation ID — §4.1 — not the original request's). The ack is *not*
re-derived from the hash (a hash cannot reconstruct a token). No
`expected_version` check applies; the ack's `version` is always the stored
creation value 0. Same-payload / different-payload idempotency behavior is
unchanged: same-payload retry ⇒ this replay; different payload under the
same `(player_id, command_id)` ⇒ `DUPLICATE_COMMAND` (§10).

**Retention coordination (normative — Stage 2.9).** The semantic replay
guarantee and its recovery material live and die together:
`games.invitation_token_encrypted` is retained **at least as long as the
corresponding `create_requests` record** (§7.3 retention) and is **never
nulled while this section's replay is still promised** — nulling the
ciphertext while the idempotency record remains would break the
semantic-replay contract above (the replay path decrypts this column).
In the initial release neither is expired: `create_requests` records and
the ciphertext are retained with the game, and finished games are
retained indefinitely (§7.6/§7.8; owner-approved decision #3). Token
**redemption** invalidation when the game leaves `WaitingForPlayers`
(§9.6) does **not** expire the `create_requests` record or the
ciphertext — redemption validity and acknowledgement-recovery retention
are distinct concepts and must not be conflated. Any future policy that
introduces bounded idempotency retention must expire the
`create_requests` record, the encrypted recovery material, **and** this
replay guarantee **together** (§7.3).

**Why not the alternatives (evaluated, not adopted):**

1. **Explicit token rotation/reissuance after creation** (issue a new token
   when the original ack cannot be delivered): preserves the original
   `game_id` but returns a *different* token than the original ack — it
   breaks semantic replay (§8.8 acknowledgement behavior), contradicts
   "issued once" (§9.6), and requires invalidating the original token
   atomically with the new one or two tokens stay valid. Rejected: it
   changes the ack contract and the token lifecycle to solve a delivery
   problem the ciphertext column solves directly.
2. **Record-only idempotency** (store `game_id` + ack shape, no token):
    the replay cannot carry the original token, so the retry either gets a
    `game_id` with no join secret (invite unrecoverable — the creator must
    recreate the game) or a modified ack variant (`token_recovered: false`
    — a wire change). Rejected: it fails the §8.8 semantic-replay
    guarantee for the one field the creator actually needs.
3. **Plaintext token column**: trivially recoverable but violates the
    §9.6 hash-only storage contract and the §14A D-5 boundary. Rejected.
4. **Wire-byte replay** (store the exact original serialized `GameCreated`
    ack and replay those bytes): evaluated and rejected (Stage 2.8). Storing
    the serialized ack would store the **plaintext token** a second time —
    either directly (violating §9.6/§14A D-5) or behind a second encryption
    layer duplicating the §8.8 envelope. Protobuf serialization is not
    guaranteed byte-stable across library versions, so a wire-byte contract
    would also pin the implementation to one serializer build. Operational
    cost (a second secret-bearing column, dual-decrypt paths, version-pinned
    bytes) buys nothing the semantic contract does not: no client may depend
    on serialized-byte identity, and the outer `request_id` differs per
    request anyway (§4.1). Rejected.

**Operational trade-offs (accepted).** The design adds one table, one
nullable column, and one server-managed data key. The data key is a new
secret to provision, back up, and rotate: losing it makes unreplayed
create acks unrecoverable (the game itself and its hash verification are
unaffected — only ack recovery fails); rotation requires re-encrypting
every non-nulled row (deferred — the initial release has one key, one
rotation path is a future operational task). The blast radius is bounded:
the column protects a secret that is already single-use,
lifecycle-bound, and revocable by cancelling the game (§9.6 validity
window); a database-only leak exposes ciphertext, not tokens or hashes'
preimages.

---

## 9. Authentication and authorization

### 9.1 Abstraction (`game-server::security`)

```text
trait SessionVerifier: Send + Sync {
  async fn verify(&self, req: &UpgradeRequest) -> Result<VerifiedPrincipal, AuthError>
}

trait AuthProvider: Send + Sync {
  // future real-provider integration point (login/register/session lifecycle)
}

struct VerifiedPrincipal {
  player_id: PlayerId,     // stable UUID, the ONLY identity used in game state
  auth_method: AuthMethod, // cookie | ticket | (future provider)
  verified_at: SystemTime,
}
```

`PlayerId` is a stable newtype (UUID) defined in `chess-models`; it is the
sole identity referenced by seats, subscriptions, and command authorization.

### 9.2 Upgrade-time binding

Identity is resolved **during the HTTP upgrade**, before any WebSocket frame
exists (carries forward the rev. 2 §4.1 principle, now behind the
abstraction):

1. **Web:** the session cookie rides the upgrade request (same-origin WSS).
2. **Desktop/mobile WebView:** if cookie state is unreliable (platform
   spike, platform-support.md), the client calls an authenticated server
   function `issue_ws_ticket(game_id_hint)` and connects to
   `wss://host/ws/game?ticket=<t>`. Tickets are single-use, high-entropy
   (≥128-bit), TTL ~30 s, consumed atomically (`remove_if_valid`); the
   upgrade route logs with `?ticket=` redacted.
3. The `SessionVerifier` resolves the principal **before** `WebSocketUpgrade`
   completes; failure ⇒ HTTP 401 (handshake fails, no message exists).
4. On success the server binds `ConnectionId → VerifiedPrincipal`.

### 9.3 In-memory dev/test implementation

- An in-memory `SessionVerifier` with seeded test players is provided for
  development and tests (P3-M1–M3 need authenticated sessions without a real
  provider).
- It is enabled **only** under a dev/test feature; config validation
  **rejects** it when the production flag is set.

**Four distinct state layers** — the identity story for refresh and restart:

| Layer | What it is | Lifetime |
|---|---|---|
| Ephemeral connection state | the WS `ConnectionId`, socket, and logical subscription (§6.3/§6.4) | dies with the socket; never an identity |
| Dev/test auth-session state | session cookies / WS tickets resolved by the in-memory verifier (§9.2) | in-memory only; **lost on server restart**; a stale credential gets HTTP 401 |
| Stable dev/test player identity | the seeded test-player `PlayerId`s (§9.1), deterministic under the test seed configuration | **stable across restarts** (re-seeded deterministically); the only identity referenced by seats and command authorization (§9.4) |
| Durable game/seat state | `games` / `game_players` / `game_moves` rows (§7) | survives restarts (§7.7); independent of any session |

- **Two browser test clients** obtain distinct identities by authenticating
  at upgrade (§9.2) with two distinct seeded dev credentials;
  client-supplied identity fields are ignored (§9.4).
- **Page refresh:** the session cookie survives; the client re-authenticates
  with the same credential, resolves the same `PlayerId`, and `RequestSync`s
  from its watermark (§6.6).
- **Server restart (dev/test only):** the auth-session layer is empty (§14
  #6), so the previous credential is rejected (401). The client/harness
  re-authenticates with its seeded dev credential, resolves the **same**
  `PlayerId`, and the durable seat mapping (§7) lets it resume and resync.
  This is re-authentication, **not** automatic session recovery; single-use
  WS tickets (§9.2) are consumed at upgrade and are not a restart-recovery
  path.
- Seed-stability is a dev/test property, not a session-recovery promise: in
  production the session layer is a real auth provider (decision #1, §9.5,
  ADR-0009, roadmap P5).
- **Owner-approved boundary (decision #6, 2026-12-14):** these in-memory
  guest sessions are **dev/test only** — never persisted across restarts and
  never production authentication; restart-resume means re-authenticating
  with the seeded credential (above), **not** automatic session recovery.

### 9.4 Security invariants (normative)

1. **Every WebSocket connection authenticates** at upgrade; unauthenticated
   connections receive no game messages.
2. **Player identity comes only from the verified principal.** Client-
   supplied identity fields anywhere in the protocol are **ignored**.
3. **Only seated players** may issue game commands for a game — both
   mutating commands and `RequestSync` (§4.3) (membership checked per
   command, §8.2 step 6).
4. Authorization is enforced **server-side**; client-side checks are
   convenience only (root AGENTS.md rule).

### 9.5 Real provider — deferred (owner-approved, 2026-12-14)

The real auth provider (session store, registration/login flow) deferral is
**owner-approved** (decision #1, §14, 2026-12-14) and **deferred to P5**. It
must **not** block P3-M1–M3 (models/protocol, app foundation, persistence),
which proceed against the abstraction + in-memory implementation. Real-
provider integration **is a prerequisite for the transport milestone (P3-M4)
reaching production readiness** — P3-M4 may be built and tested against the
in-memory verifier, but shipping P3-M4 to real users requires a resolved
provider. See [ADR-0009](decisions/0009-auth-abstraction.md) and §14.

The real provider replaces the **session layer** (credential
verification), not the `PlayerId` identity contract: seats, subscriptions,
and command authorization (§9.4) keep referencing the stable `PlayerId`,
and the dev/test restart-resume behavior documented in §9.3 is a property
of the seeded dev/test identity, not of the production session mechanism.

### 9.6 Invitation tokens (normative — owner-approved decision #5, 2026-12-14)

Game joining is authorized by a **dedicated single-use invitation token**,
not by the `game_id`:

- **Shape:** `InvitationToken` is a newtype in `chess-models` (P3-M1 scope,
  ADR-0003 rev. 3) — a high-entropy random value of **at least 128 bits**
  from a CSPRNG, represented on the wire as a string in `JoinGame` (§4.2).
- **Issuance:** issued **once** by the server when a game is created; the
  `CreateGame` `CommandAck` carries `game_id` + `invitation_token` to the
  creator only. It is never included in snapshots, `GameEvent`s, lobby
  listings, or logs (log redaction applies, same hygiene as the §9.2
  tickets). A lost ack is recoverable **without re-issuance**: the §8.8
  create-replay path reconstructs the ack (recovered from the encrypted
  column, §7.3) as a **semantically identical** ack (§8.8, Stage 2.8), so
  "issued once" and semantic replay both hold.
- **Rev. 4 (owner-approved 2026-12-16 — ADR-0005 §11):** the invitation token
  is generated by the **repository** as part of `CreateGame` (the caller
  supplies neither token nor `game_id`); `create_game` returns it in a
  transient `CreatedGame` result, which the registry maps to
  `CommandAck::GameCreated`. The plaintext token therefore exists **only in
  transient memory** — the `CreatedGame` result and the reconstructed ack —
  and is never persisted, logged, echoed, or included in any snapshot/event;
  the **stored** contract below (hash-only + recovery-only ciphertext) is
  unchanged. This is the same boundary as the P3-M2 registry's transient
  accepted-command ack cache: a **stored** plaintext would violate the
  hash-only rule; a **transient in-memory** ack carrying it does not.
- **Bearer redemption (normative — Stage 2.6):** the token is a
  **bearer credential bound to its `game_id` and the remaining seat** —
  *possession* authorizes an otherwise eligible authenticated **unseated**
  player to claim the designated seat. It is **not** bound to a recipient
  `PlayerId`: issuance happens at `CreateGame`, before any invitee exists,
  and the wire format has no recipient field — binding it to a player would
  require recipient identification at issuance, a protocol change, and
  re-issuance on every recipient change. The product requirement is the
  join *link* (P4 lobby / shared invite): whoever holds the link joins.
  Consequences of the bearer model, stated precisely:
  - The presenting player must be **authenticated** (§9.4 — the principal
    comes from the upgrade-time verification, never from the token) and
    **unseated**; the token claims the seat its game leaves free (the
    creator's chosen color determines which seat remains, §5.2).
  - **Wrong-seat behavior:** "wrong seat" is not a distinct rejection —
    there is exactly one free seat while the game is `WaitingForPlayers`, so
    any eligible unseated player takes it. A token presented by an
    **already-seated** player, or when the game has **two seats**, is
    rejected by the ordinary seat rules (`SEAT_TAKEN` / `GAME_FULL` /
    lifecycle `GAME_NOT_ACTIVE`), not by `invalid_invitation`; the token
    stays valid (no consumption on failed seat assignment, below).
  - A token presented by an **authenticated but not-yet-seated** player of a
    *different* game ⇒ `invalid_invitation` (no oracle, below) — the binding
    is to the game, not to the player.
- **Verification:** `JoinGame` requires a valid token for the target
  `game_id`. Unknown, consumed, or expired tokens, and tokens presented for
  a different game, all produce the **same** error — `NOT_AUTHORIZED` with
  subcode `invalid_invitation` (§10) — so no oracle distinguishes them.
- **Single-use:** consumption is **atomic**; concurrent joins presenting the
  same token ⇒ exactly one winner (the same pattern as the §9.2 WS tickets);
  losers get `invalid_invitation`.
- **Validity window:** a token is valid only while its game is
  `WaitingForPlayers` and the token is unconsumed. An independent TTL or a
  revocation mechanism is a future refinement; neither would change the
  protocol shape.
- **Hashing contract (normative — Stage 2.6):** the token is stored and
  compared as a **fixed-size digest, never as plaintext**:
  - **Generation:** 32 random bytes (256 bits, §14A D-5) from a CSPRNG.
  - **Wire representation:** the token's raw 32 bytes are **URL-safe
    base64-encoded without padding** for shareable join links (§14A D-5);
    the `JoinGame` wire field stays a string (§4.2) — the encoding is a
    transport representation of the same value, not a second token.
  - **Stored/compared value:** **SHA-256** over the **raw 32 token bytes**
    (the decoded value — *not* the base64 string, so encoding choices never
    change the digest), stored as a fixed 32-byte digest. **Representation
    (normative — Stage 2.8):** the durable store keeps the digest as
    PostgreSQL **`BYTEA` holding exactly 32 bytes** (`invitation_token_hash
    BYTEA NOT NULL CHECK (octet_length(...) = 32)`, §7.3) — the raw SHA-256
    output, no textual encoding at rest; the in-memory dev/test store keeps
    the same raw 32-byte value.
  - **Verification procedure (normative — Stage 2.8):** on `JoinGame`, the
    server (1) decodes the wire token string as **URL-safe base64 without
    padding**; (2) rejects any value that does not decode to **exactly 32
    bytes** with the same `invalid_invitation` error as any other failure
    (no oracle); (3) computes SHA-256 over the fixed domain-separation
    prefix concatenated with the decoded raw bytes; (4) compares the
    computed digest against the stored 32-byte digest with a **fixed-size
    constant-time comparison**; (5) never stores, logs, or echoes the raw
    token at any step.
  - **Domain separation:** the digest input is the UTF-8 prefix
    `"chess.invitation-token.v1"` concatenated with the raw 32 bytes. The
    prefix makes token digests **cross-domain-confusion-resistant**: a
    digest computed under this prefix cannot be mistaken for (or replayed
    as) a digest of any other 32-byte secret hashed without the prefix,
    and the fixed, length-delimited-by-construction input prevents an
    attacker from crafting a *different* secret whose prefixed digest
    matches a token digest by simple concatenation tricks. It does **not**
    make hash collisions mathematically impossible — collision
    resistance remains a property of SHA-256 (256-bit digest, ~2¹²⁸ work
    for a birthday collision), which is ample for this threat model. The
    prefix is part of the hashing contract; changing it changes stored
    digests.
  - **Why not a slow password hash (argon2/bcrypt):** those defend *low-
    entropy human-chosen* secrets against offline guessing. This token is
    256 bits of uniform CSPRNG entropy — infeasible to guess or brute-force
    by construction — so a plain SHA-256 digest is sufficient and cheaper;
    the digest exists to keep *stored/compared* values and any accidental
    leak (backup, log line) from exposing the plaintext, not to slow
    attackers down. The same §9.2-ticket hygiene applies: the raw value is
    never persisted, logged, or echoed in errors (redaction audit, §14A
    D-5).
- **Rev. 5 clarification (P3-M2 scope, §14A proposal D-5; bearer wording
  reconciled by Stage 2.7):** "expired" means
  **lifecycle-bound invalidation** — the game left `WaitingForPlayers`
  (joined, cancelled, or finished) — and there is **no independent TTL** at
  P3-M2. A token is therefore invalid when: it is unknown, it is already
  consumed, or its game is not `WaitingForPlayers` (wrong-game or
  wrong-state). *(Stage 2.7: the rev. 5 clause "or the presenting player is
  not the one being seated" is **superseded** — it described the pre-bearer
  recipient-bound model. Under the rev. 6 bearer model the token is bound
  to `game_id` + the remaining seat, not to a recipient `PlayerId`; an
  unseated presenter's seat eligibility is an ordinary seat rule, not a
  token-validity condition.)* An expiry test suite
  exercises the lifecycle-bound invalidation path. An independent TTL/
  revocation mechanism stays a future refinement and does not change the
  protocol shape.
- **Storage-boundary shape (rev. 5 clarification; Stage 2.7 amendment):**
  P3-M2 defines and
  enforces the **storage boundary shape** — the persistence-facing layer
  stores and compares **hashes only**, never plaintext (the in-memory
  dev/test store keeps hashes only, same shape the durable store will use).
  *Stage 2.7:* the boundary admits exactly one additional,
  **recovery-only** element — the encrypted token column of §7.3/§8.8
  (ciphertext under a server-managed data key, never plaintext, decrypted
  solely to replay a lost `CreateGame` ack; never used for join
  verification). Everything else about the boundary is unchanged.
  **Durable** hash-only persistence (migration + repository) is P3-M3
  (§7.8; roadmap P3-M3). P3-M2 introduces no persistence mechanism of its
  own and no Redis.
- **Persistence (P3-M3):** tokens are stored **hashed only** per the
  hashing contract above (SHA-256, domain-separated, 32-byte digest stored
  as `BYTEA` — §7.3, Stage 2.8); the exact storage shape is an additive
  P3-M3 schema detail. *Stage 2.7:* the
  durable shape includes `games.invitation_token_hash` (verification) and
  `games.invitation_token_encrypted` (recovery-only, §8.8), plus the
  `create_requests` record.
- **Rev. 5 (P3-M2 scope, §14A proposal D-5):** randomness is **256 bits**
  (recommendation; the contract floor stays ≥128 bits), encoded **URL-safe**
  for shareable join links; issuance and verification use the approved
  in-memory dev/test infrastructure; failed validation or failed seat
  assignment must **not** consume a valid token (consumption is atomic with
  successful assignment, §8.2); P3-M2 acceptance criteria and the test matrix
  (invalid / expired / replayed / wrong-game / wrong-seat / failed-
  assignment / concurrent-consumption) are fixed in the roadmap P3-M2.
- **Distinct from the §9.2 WS ticket:** the ticket is a **transport
  credential** (upgrade-time identity, ~30 s TTL, one connection); the
  invitation token is a **game-join secret** (membership authorization,
  §9.4). They are never interchangeable.
- **`game_id` is not an authorization secret:** it remains the public
  identifier for lookup, sync, and reconnection (§4.3, §6).
- **Milestone split:** shapes in **P3-M1** (`InvitationToken` newtype,
  `JoinGame` field); issuance, verification, and single-use consumption in
  **P3-M2** (create/join application logic); lobby sharing flow in **P4**.

---

## 10. Error taxonomy

Errors are **typed** (`code` + `subcode`), never parsed from human-readable
text by clients. `classification` tells the client how to react.

| Code | Meaning | Subcodes (stable) | Classification |
|---|---|---|---|
| `UNAUTHENTICATED` | Upgrade/auth failed | `upgrade_rejected` | terminal (connection) |
| `NOT_AUTHORIZED` | Not a seated member, or invalid join secret | `not_seated`, `invalid_invitation` (§9.6) | terminal (command) |
| `GAME_NOT_FOUND` | Unknown `game_id` | — | terminal |
| `GAME_FULL` | No free seat | `seats_taken` | terminal |
| `SEAT_TAKEN` | Seat/color already taken, or same player both seats | `seat_taken`, `same_player_both_seats` | terminal |
| `GAME_NOT_ACTIVE` | Wrong lifecycle state for the command | `not_started`, `already_finished`, `cancelled` | terminal (command); resync if client view stale |
| `NOT_YOUR_TURN` | Not the player to move | `wrong_color` | terminal; resync if stale |
| `STALE_VERSION` | `expected_version` ≠ current | `version_mismatch` | **requires sync** (carries `current_version`) |
| `ILLEGAL_MOVE` | Move rejected by chess-core | `malformed_uci`, `not_a_legal_move`, `game_already_over` | terminal |
| `DUPLICATE_COMMAND` | Same `command_id`, **different** payload | `conflicting_payload` | terminal (same-payload replay returns the stored result, §8.2 steps 3, 5; CreateGame via §8.8) |
| `DRAW_OFFER_NOT_PENDING` | Draw-offer policy violation (§5.5) | `no_pending_offer`, `not_opponent`, `offer_already_pending` | terminal |
| `INVALID_COMMAND` | Malformed/unknown command | `unknown_variant`, `missing_required_field`, `bad_payload` | terminal |
| `PROTOCOL_VERSION_UNSUPPORTED` | Major-version mismatch | `major_mismatch` | terminal (close) |
| `INTERNAL_ERROR` | Persistence/internal failure | `persistence`, `internal` | **retryable** |

Classification semantics:

- **retryable** — the client may resend the *same* `command_id` (idempotent
  replay, §8.2 steps 3, 5; CreateGame via §8.8).
- **requires sync** — the client's view is behind; `RequestSync` for a fresh
  snapshot before retrying with a new `expected_version`.
- **terminal** — the command will not succeed as stated; the client must
  change intent (or, for `UNAUTHENTICATED`/`PROTOCOL_VERSION_UNSUPPORTED`,
  re-establish the connection).

Every error carries `request_id` (correlation) and, where meaningful,
`current_version`. Client behavior per code is a property of the taxonomy —
a table in client code, not scattered handlers.

---

## 11. Deployment and infrastructure

### 11.1 Initial deployment (normative)

- **Single instance** of the existing Axum server (ADR-0001); **no separate
  server process**.
- **PostgreSQL** authoritative (§7.1); **version checks + optimistic
  concurrency** (§8); **no Redis**.
- **File adapter for dev/test only** (§7.7).
- Reuse the existing Axum entrypoint and the `GET /ws/game` route (§3).
- **Operational limits (owner-approved decision #7, §14):** conservative WS
  message-size caps, per-connection rate limits, and a maximum concurrent-
  connection count, enforced at the **axum boundary** (transport layer; game
  logic untouched). Exact thresholds are selected, documented, and tested
  **before the production release** — part of the P3-M4 production-readiness
  gate (roadmap P3-M4). No values are fixed in this document.

### 11.2 Future scaling seams (documented, NOT implemented)

The initial design keeps distribution seams behind traits so they can be
added later without rewriting game logic. These are **documented only**:

| Concern | Single instance (now) | Future (multi-instance) |
|---|---|---|
| Cross-instance event fan-out | in-process registry (§6.4) | pub/sub or relay behind the publish path |
| Connection ownership | local connections | sticky routing / gateway; node→node relay |
| Presence distribution | local subscription sets | shared presence store |
| Cache invalidation | none (no cache layer) | invalidation keyed by `(game_id, version)` |
| Recovery / subscription coordination | per-process registry + DB recovery (§7.7) | ownership claim + cross-node resync |

**Explicitly out of scope:** Kubernetes, distributed locks, multi-region,
horizontal multi-instance. The honest statement: distribution *will* require
new components; what the design preserves is that none of them leak into
`game-server` game logic or the protocol — they slot in behind the registry,
publish path, and repository traits.

---

## 12. Testing and validation strategy

| Level | Tests |
|---|---|
| Unit (chess-protocol) | Protobuf ser/de round-trips; envelope version negotiation; compatibility rules (§4.5): reserved numbers, additive-only minor, major-mismatch rejection |
| Unit (game-server) | Command pipeline matrix (membership/lifecycle/turn/version/idempotency); expected-version validation + monotonic version progression (in-memory; SQL CAS tested at P3-M3, §8.7); lifecycle validation; draw-offer policy (§5.5, every invalid transition); draw-claim granted/inadmissible; automatic draws; invitation-token issuance/verification/single-use consumption (§9.6), incl. concurrent-replay exactly-one-winner and invalid/consumed/wrong-game ⇒ `invalid_invitation`; deterministic reconstruction (§7.5); error taxonomy mapping (§10) |
| Unit (persistence) | PG transaction atomicity; unique constraints (seats, idempotency key, ply); file-adapter atomic replacement, corruption detection, quarantine-on-corruption, restart recovery |
| Sync | Snapshot version/gap detection; **snapshot/subscription race** (§6.3): no committed transition lost between snapshot and subscribe; multi-device fan-out (§6.4); duplicate/stale event idempotency (§6.2) |
| Concurrency | Concurrent commands on one game (stale `expected_version` ⇒ `STALE_VERSION` at the step-9 check; the step-11 CAS is the defensive backstop, §8.3); duplicate `command_id` same-payload (replay) and different-payload (`DUPLICATE_COMMAND`); **concurrent identical retries** — two requests with the same `(game_id, player_id, command_id)` and the same payload arrive concurrently: the first request commits; the second **replays the original stored result via the post-lock re-lookup (§8.2 step 5) — not `STALE_VERSION`** — and exactly one move and one version increment are committed (§12.1, against real PostgreSQL); concurrent duplicate inserts (DB constraint backstop, §8.4) |
| Integration (in-proc axum) | Upgrade auth (cookie ok, ticket ok, ticket replay ⇒ 401, expired ⇒ 401); `ConnectionReady`; `RequestSync` → snapshot → events; `RequestSync` while not seated ⇒ `NOT_AUTHORIZED`; `JoinGame` with invalid/consumed/wrong-game token ⇒ `NOT_AUTHORIZED`/`invalid_invitation` (§9.6); persistence failure ⇒ `INTERNAL_ERROR`, no broadcast, no accepted ack |
| E2E (two real WS clients, tokio-tungstenite dev-dep) | Full game to checkmate; drop/reconnect mid-game with snapshot resync; multi-device (two connections, one player) both receive events; server restart ⇒ reconnect + snapshot consistent with durable state (the client re-authenticates with its seeded dev credential, §9.3 — not automatic session recovery); duplicate `command_id` after ack loss |
| Browser E2E (MVP gate, P4) | Dioxus web client + server host: two browser contexts play a complete game online; reconnect after refresh |

### 12.1 PostgreSQL test policy (P3-M3)

- **Preferred:** exercise the PG adapter against a **real PostgreSQL** —
  Docker, Testcontainers, or the existing CI service — to validate
  transactions, unique constraints, and concurrency (stale-version
  rejections, duplicate
  inserts, concurrent identical-retry replay, §8.2 step 5).
- **Not an unconditional developer-machine requirement:** developers without
  Docker/PG may run the fallback.
- **Fallback:** unit tests for the transaction logic (against the trait,
  with a fake/in-memory repository) **plus** file-adapter tests. The fallback
  validates *application* logic, **not** real PG concurrency.
- **Documentation rule:** every test report must state **which guarantees
  were validated against real PostgreSQL** and which were validated only via
  the fallback. **Never claim fallback tests prove PG concurrency.**
- **P3-M3 acceptance requirement (Stage 3.0).** The P3-M3 milestone must
  provide a **real PostgreSQL environment** (CI service container or
  Testcontainers — the concrete mechanism is an implementation choice the
  milestone must specify) and pass, against it: concurrent same-key
  `CreateGame` (exactly one committed game); same-key / different-payload
  `CreateGame` ⇒ `DUPLICATE_COMMAND`; concurrent commands on the same game
  (stale ⇒ `STALE_VERSION`; concurrent identical retries ⇒ post-lock
  replay, §8.2 step 5); rollback behavior (any mid-transaction failure ⇒ no
  rows visible, no ack, §8.5); `23505` recovery (rollback + fresh
  transaction with idempotency lookup, §8.4); `40P01`/`40001` bounded retry
  (original `command_id`/payload preserved); atomic persistence of game
  state + move rows + command result + CreateGame recovery data in one
  unit; restart/reconnect recovery (§7.2 `load_active_games` + §7.5
  reconstruction); token recovery after restart and fail-closed behavior
  when the key is unavailable (§8.8). Mocks and fakes prove application
  logic only — never PG locking or transaction semantics.

---

## 13. Initial exclusions

Excluded from the initial release (each is a future extension, not an
oversight):

- **Clocks** (and therefore flag-fall forfeits, clock recovery, and the
  FIDE §9.5.3 claim-penalty ledger — §5.6/§5.7)
- **AI opponents** (roadmap P6)
- **Spectators**
- **Chat**
- **Tournaments**
- **Matchmaking & ratings**
- **Leaderboards**
- **Chess960**
- **PGN** import/export
- **3D rendering** (roadmap P8)
- **Redis** (any role)
- **Horizontal multi-instance** distribution
- **Kubernetes**
- **Multi-region**

Discovery in the initial release is **private game creation +
invitation/joining** (§4.3) — the invite secret is the single-use
`invitation_token` (§9.6), not the public `game_id`.

---

## 14. Owner decisions (approved 2026-12-14)

Recorded here rather than guessed; each blocked only the milestone noted.
Decisions 1–5 were recorded at rev. 3; decisions 6–7 and the recommendation
under #5 were added by the 2026-12-13 documentation reconciliation
(review-notes round 13). Round 14 (Stage 1.1 consistency corrections, also
2026-12-13) fixed stale section references, aligned the §8.2 transaction
sequence with its §8.3/§8.4 explanations, and clarified the identity model
(§9.3) and the #5/#6 timing below. Round 15 (Stage 1.2, same day) corrected
the concurrent idempotency retry race (§8.2 post-lock re-lookup, §8.4) and
split the concurrency contract into behavioral invariants vs
PostgreSQL-specific mechanisms (§8.7; P3-M2 vs P3-M3). Round 16 (Stage 1.3,
2026-12-14) reconciled §8.6/§8.7 (keyed mutex vs PostgreSQL row lock, no
distributed locks) and specified the P3-M3 isolation level, retry, and
unique-constraint recovery semantics (§8.4). Round 17 (Stage 1.4, same day)
aligned the adapter concurrency wording: P3-M2 acceptance now states
expected-version validation + monotonic progression under the keyed mutex
(SQL CAS reserved for P3-M3), the file adapter's read-modify-write
serialization is explicit (§7.7), and §8.3 distinguishes the step-9
expected-version check (normal stale rejection) from the step-11 CAS
(defensive safeguard) — wording alignment only; no decision approved.
Round 18 (Stage 1.5, same day) finalized the adapter concurrency contract:
§7.7 spells out the full file-adapter critical section (load, idempotency
lookup, membership/lifecycle and expected-version validation, transition
computation, atomic replacement, then in-memory update and publish only
after replacement succeeds) and the rename-gives-visibility-not-
serialization clarification, with ADR-0005 and roadmap P3-M3 aligned; §8.3
adds that a zero-row CAS result is not the normal concurrency-loser path.
Round 19 (Stage 2.0, same day) recorded the **owner's approval of all seven
decisions below**; each item now carries the recorded owner decision, and the
affected contracts were updated accordingly (§4.2/§4.3/§4.6/§5.2/§7.8/§9.3/
§9.5/§9.6/§10/§11.1/§12, ADR-0003 → rev. 3, ADR-0006 → rev. 4, ADR-0009 →
rev. 2, roadmap → rev. 4). The items below were proposals when recorded; as
of round 19 all seven are owner-approved. Recording the approvals does **not**
approve this document or any ADR as a whole — that remains a separate gate
(§1.3).

### 1. Real auth provider (session store, registration/login)

- **Current proposal:** Defer; build P3-M1–M3 against the `SessionVerifier`
  abstraction + in-memory impl (§9.5). P3-M4 may be built and tested
  against the in-memory verifier, but production readiness requires the
  resolved provider (§9.5, ADR-0009).
- **Recommendation:** None beyond the deferral — the abstraction exists
  precisely so this choice can wait.
- **Consequences:** Deferring keeps P3 moving; a later provider choice
  swaps the `AuthProvider` implementation without protocol or persistence
  changes.
- **Blocks:** P3-M4 production readiness only.
- **Owner decision (2026-12-14):** approved — defer the real provider to P5;
  P3-M1–M3 proceed against the `SessionVerifier` abstraction + in-memory
  impl; P3-M4 may be built and tested against it, but production readiness
  requires the resolved provider (§9.5, ADR-0009 rev. 2). The concrete
  provider selection remains open until P5 entry.

### 2. Exact protoc version to pin

- **Current proposal:** Pin in the P3-M1 build documentation; the CI
  protobuf-check job enforces it (§4.6).
- **Recommendation:** Pin the latest stable `protoc` available at P3-M1
  start; record the exact version in the build doc and CI.
- **Consequences:** A pinned version keeps generated code reproducible;
  drift fails the protobuf-check job instead of silently changing wire
  types.
- **Blocks:** P3-M1 build doc (not design).
- **Owner decision (2026-12-14):** approved — pin the latest stable `protoc`
  available at P3-M1 start; record the exact version in the build doc and
  enforce it in CI (§4.6).

### 3. Archival timing/automation (`Finished → Archived`)

- **Current proposal:** No automation in the initial release; retain
  Finished indefinitely (§7.8).
- **Recommendation:** Keep the none/manual policy until storage evidence
  demands automation.
- **Consequences:** Retention stays simple and predictable; a future
  archival job is additive and does not change the state machine.
- **Blocks:** Future archival feature only.
- **Owner decision (2026-12-14):** approved — retain Finished games
  indefinitely; **no automatic archival or deletion**; manual archival only
  later if operational evidence justifies it (§7.8).

### 4. Color assignment at creation

- **Current proposal:** Creator chooses white/black (default white) (§4.3).
- **Recommendation:** Keep creator's choice with default white; fairness
  refinements (e.g. alternating colors in rematches) can come later
  without changing the creation flow.
- **Consequences:** Deterministic, testable seat assignment; the unique
  seat constraints (§7.4) are unaffected.
- **Blocks:** P3-M1 (confirm; low risk).
- **Owner decision (2026-12-14):** approved — creator chooses White or Black
  at creation, **White default**; recorded consistently in §4.2/§4.3/§5.2 and
  the protocol envelope.

### 5. Invite secret (invitation token — adopted)

- **Decision (approved 2026-12-14):** use a **separate high-entropy
  single-use invitation token** instead of the public `game_id` as the join
  authorization secret. The `game_id` remains the public identifier for
  lookup, resync, and reconnection. The normative definition is §9.6:
  `InvitationToken` newtype in `chess-models`; `JoinGame { game_id,
  invitation_token }` (§4.2); `NOT_AUTHORIZED` / `invalid_invitation` (§10).
- **Rationale (as recommended by the 2026-12-13 reconciliation):** the
  `game_id` also serves lookup, resync, and reconnection, so treating it as
  the join secret couples authorization to an identifier that is widely
  shared and logged; a dedicated token can expire and be revoked
  independently.
- **Consequences:** invitation issuance/verification/single-use consumption
  is added to the create/join application logic (**P3-M2**) and the lobby
  flow (**P4**); tokens are stored **hashed only** (P3-M3; Stage 2.7 adds
  the recovery-only encrypted column of §7.3/§8.8, which does not weaken
  this — plaintext is never stored and verification stays hash-only); the token is
  distinct from the §9.2 WS transport ticket and is never a substitute for
  it.
- **Decision timing (resolved round 19):** the shape was needed before the
  P3-M1 protocol/model definitions are finalized — decided 2026-12-14, so
  the `.proto` and `chess-models` shapes (§4.2, §9.6) are fixed accordingly.
  P3-M1 defines the shapes only.
- **Interfaces/models:** the `chess-protocol` `ClientMessage::JoinGame`
  definition (§4.2), the §4.3 create/join operation surface, and the
  `InvitationToken` newtype in `chess-models` (P3-M1 scope, ADR-0003 rev. 3).
- **Blocks:** none — shapes recorded; P3-M1 was gated on the ADR-0003 rev. 3 /
  ADR-0006 rev. 4 approvals (**both approved 2026-12-14**, round 21, commit
  `ccb20a3`), which satisfied the P3-M1 gate and authorized P3-M1
  implementation only (rounds 22–23.5; P3-M1 delivered in commit `ae425ad`).
- **Owner decision (2026-12-14):** approved — recommendation adopted; §9.6
  is normative.

### 6. Guest-session persistence and lifetime (added by the 2026-12-13 reconciliation; clarified round 14)

- **Current proposal:** In-memory dev/test guest sessions (§9.3) are
  dev/test-only and are **lost on server restart**; guests are never
  production authentication.
- **Clarification (round 14):** what is lost on restart is the
  **auth-session layer** (§9.3); the seeded `PlayerId` and the durable
  game/seat state (§7) are **not** lost. Re-establishing the same identity
  after a restart is therefore possible in dev/test — but **only** by
  re-authenticating with the seeded dev credential (§9.3), not by automatic
  session recovery. The restart-recovery E2E (§12; roadmap P3-M4) depends
  on the harness re-authenticating and must not be read as automatic
  recovery.
- **Recommendation:** Keep the in-memory verifier strictly behind the
  dev/test feature; production always uses a real provider (decision #1).
- **Consequences:** Guest auth-session state does not survive restarts
  outside dev/test — acceptable because production accounts land in P5, and
  the restart-recovery tests (§12) already assume durable state for seated
  games plus the §9.3 re-authentication path.
- **Blocks:** P3-M4 restart-E2E re-auth path (harness responsibility);
  P4 guest profile display (low risk).
- **Owner decision (2026-12-14):** approved — the in-memory guest sessions
  are **dev/test only**, never persisted across restarts, and never
  production authentication; restart-resume means re-authenticating with the
  seeded credential (§9.3), **not** automatic session recovery; production
  always uses a real provider (decision #1).

### 7. Operational limits for production (added by the 2026-12-13 reconciliation)

- **Current state:** rev. 4 §11.1 requires conservative limits enforced at
  the axum boundary; exact thresholds are not yet fixed (deliberately).
- **Recommendation (as recorded):** Set conservative defaults before real
  users arrive: per-message size caps (Protobuf frame limits), per-connection
  command rate limits, and a global connection ceiling — enforced at the axum
  layer without touching game logic.
- **Consequences:** Limits protect the single-instance deployment (§11.1)
  from trivial abuse; they are tunable and change neither the protocol nor
  the command pipeline.
- **Blocks:** P3-M4 production readiness (operational, not design).
- **Owner decision (2026-12-14):** approved — conservative WS message-size
  caps, per-connection rate limits, and a maximum concurrent-connection count
  enforced at the axum boundary (§11.1); exact thresholds are selected,
  documented, and tested **before the production release** (P3-M4
  production-readiness gate). No values are fixed in this document.

No conflict in this consolidation required a guess: every superseded rev. 2
statement is mapped in §1.2, and the items above are product choices, not
documentation contradictions.

---

## 14A. Owner decisions (Stage 2.5: D-1/D-2/D-4/D-5 approved 2026-12-15; D-3 approved 2026-12-15; Stage 3.0: D-6…D-10 approved 2026-12-15; Round 49 / rev. 10: D-3/D-5/D-9 amended in place, D-11 added — approved 2026-12-16)

Added by the Stage 2.5 documentation reconciliation. These resolve the
outstanding protocol design gaps identified between the rev. 4 contract and
the P3-M1 implementation. **D-1, D-2, D-4, and D-5 are owner-approved
(2026-12-15, commit ref `0a3ddab`). **D-3 was owner-approved 2026-12-15**
(round 45). D-6…D-10 were added by the Stage 3.0 P3-M3 persistence design
finalization and were **owner-approved 2026-12-15** (round 45), together
with ADR-0005 rev. 3. All of §14A D-1…D-10 are now approved. They complement
§14 (the seven 2026-12-14 owner-approved decisions); approving any of them
does not approve this document or any ADR as a whole, and **no approval here
authorizes P3-M3 implementation** (the roadmap P3-M3 entry remains the gate).

**Round 49 / rev. 10 amendment (owner-approved 2026-12-16 — ADR-0005 rev. 4,
documentation only).** Two P3-M3 persistence-contract amendments were
owner-approved and are recorded in **ADR-0005 §11/§12**; in §14A they are
captured as **in-place amendments to D-3, D-5, and D-9** (repository-generated
`GameId` + recoverable `CreateGame` result — Decision A) and a **new decision
D-11** (durable pending draw-offer state — Decision B). No existing decision
is withdrawn or contradicted; the §9.6/§8.8 cryptographic contract, the D-6…D-10
persistence contract, and all lifecycle/draw-offer version semantics are
**unchanged**. As above, **this amendment authorizes no P3-M3 implementation**
(the roadmap P3-M3 / P3-M3.1b entry remains the gate).

### D-1. Cancellation command (`CancelGame`)

- **Historical state at proposal time (2026-12-14/15 — superseded by the
  approval below and the P3-M2 implementation):** §5.1 allowed `CancelGame*`
  in `WaitingForPlayers` and `Ready`; §5.3 defined a cancellation outcome
  (`result = cancelled`); §10 reserved `GAME_NOT_ACTIVE/cancelled`; the
  Protobuf `GameResult` enum already carried `CANCELLED = 4`. But the §4.3
  command set and `chess.proto` `ClientMessage` defined **eleven commands
  with no cancellation variant**, and the P3-M1 implementation recorded
  cancellation as a "Resign-like application outcome" (round 22) — the
  command surface and the lifecycle documentation disagreed. This state no
  longer exists.
- **Resolution (approved 2026-12-15; implemented at P3-M2):** add
  `CancelGame { game_id, command_id, expected_version }` as a twelfth
  mutating command. Authorization: **either seated player** (membership
  check, §9.4), lifecycle-valid only while the game is `WaitingForPlayers`
  or `Ready`. Success: game transitions to `Finished` with
  `result = cancelled`, version increments by one, and a `GameCancelled`
  event (§14A D-2) is published. Post-cancellation commands are rejected by
  `GAME_NOT_ACTIVE/already_finished` (the `cancelled` subcode remains for
  commands rejected *because* the game was cancelled, per §10).
- **Compatibility:** a new `ClientMessage` oneof variant is **additive** —
  existing field numbers and variants are untouched ⇒ **minor** protocol
  bump (1.0 → 1.1), **landed at P3-M2 (completed 2026-12-15)**. No
  `GameResult` enum change (`CANCELLED = 4` already existed).
- **Implementation status (P3-M2, completed 2026-12-15):** the `CancelGame`
  variant is present in the `chess.proto` `ClientMessage` surface (§4.2),
  the §4.3 operation-surface and ack tables, the §5.1 lifecycle tables, and
  the server implementation. Cancellation is **no longer** represented only
  as a Resign-like application outcome; that wording survives only as a
  historical note (§5.1). The current protocol version is **1.1** (D-4
  baseline 1.0 + the D-1/D-2 additive bump).
- **Affected documents / criteria:** this doc §4.2/§4.3 (command table),
  §5.1/§5.3 (lifecycle note), §10 (`cancelled` subcode usage), ADR-0006
  D-1 (message set, at its next revision), roadmap P3-M2 (command surface +
  tests).
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (commit ref `0a3ddab`). The lifecycle documentation, outcome table, error
  subcode, and `GameResult.CANCELLED` already assumed cancellation exists;
  adopting the real command is the minimal consistent resolution and avoids
  overloading `Resign` (whose ack/event semantics differ).

### D-2. Command acknowledgements and game-event completeness

- **Historical state at proposal time (2026-12-14/15 — superseded by the
  approval below and the P3-M2 implementation):** `CommandAck` had three
  variants (`GameCreated`, `MoveAccepted`, `DrawClaimResult`); `GameEvent`
  had one (`MoveApplied`). Round 22 recorded the implementation
  interpretation: "other accepted commands ack via an empty/absent result"
  and "`GameEvent` is a named set only; further variants land additively in
  P3-M2 (§4.5 rule 3)." Neither interpretation was an approved owner
  decision, and the event set could not express the §5.3 application
  outcomes or seat lifecycle to subscribers. This state no longer exists —
  see the current contract in §4.3/§4.4.
- **Resolution (approved 2026-12-15; implemented at P3-M2):**
  - **Acks:** record the empty-ack interpretation **normatively** in the §4.3
    command table and §4.4 ack table — every mutating command that needs no
    additional payload acks via the generic `CommandAccepted { command_id,
    version }` variant (added to `CommandAck`); `CreateGame`, `MakeMove`, and
    `ClaimDraw` keep their payload-carrying variants. No per-command ack
    variants are introduced beyond the three existing ones plus the generic
    one. **Stage 2.6 refinement (§4.4):** every ack — generic or
    payload-carrying — carries `command_id` and the post-transition
    authoritative `version`; `GameCreated` and `DrawClaimResult` gain both
    fields (additive oneof field additions ⇒ the same 1.0 → 1.1 minor bump
    that carries the event variants below); rejections never ack (they ack
    with `Error`, §10); a same-payload replay returns the **stored ack**
    (§8.2 steps 2, 5).
  - **Events:** add the lifecycle/state variants needed by P3-M2 (all
    additive oneof variants, §4.5 rule 3). **Envelope identity (Stage 2.6,
    §4.2/§4.4):** `game_id` and the authoritative `version` live **only** in
    the outer `GameEvent` envelope; payload variants carry actor and
    transition fields only, and the fan-out boundary assembles the envelope
    (§6.4) — no per-event duplication of `game_id`/`version`.
    - `GameCreated { creator_player_id, color }`
      (seat lifecycle — the creator taking a seat)
    - `GameJoined { player_id, color }` (second seat
      filled; the game moves `WaitingForPlayers` → `Ready`)
    - `GameStarted` (`Ready` → `Active`)
    - `GameCancelled { cancelled_by }` (from D-1)
    - `GameResigned { resigned_by, result }`
    - `DrawOffered { offerer_player_id }`
    - `DrawOfferCancelled { offerer_player_id }`
    - `DrawOfferResponded { accepted }`
      (agreed draw ⇒ `Finished/draw`)
    - `DrawClaimGranted { rule }` (granted claim ⇒
      `Finished/draw`)
    - `GameResultChanged` — **not** needed separately:
      every outcome above already carries its terminal result; the variant
      is deliberately **not** proposed.
  - `MoveApplied` keeps its move-record fields (`uci`,
    `san`, `fen`, `command_id`); its payload-level `version` field is
    **reserved** — the authoritative version is the envelope's (§4.2/§4.4),
    the field is not reused for anything else.
- **Compatibility:** all additions are **new oneof variants with fresh field
  numbers** — additive ⇒ **minor** protocol bump (1.0 → 1.1), **landed at
  P3-M2 (completed 2026-12-15; current protocol version 1.1 — see D-4)**.
  This includes the Stage 2.6 ack fields: `command_id` + `version` added to
  `GameCreated`/`DrawClaimResult`, and `version` reserved-not-read in
  `MoveApplied`'s payload. `GameCreated` as an event does not duplicate the
  `CommandAck::GameCreated` (the ack is the creator's private result; the
  event is the broadcast seat transition) — the shapes differ accordingly
  (event carries no invitation token).
- **Implementation status (P3-M2, completed 2026-12-15):** generic
  `CommandAccepted { command_id, version }` is implemented and the current
  ack set is `GameCreated` / `MoveAccepted` / `DrawClaimResult` /
  `CommandAccepted` (§4.3 ack table, §4.4); every lifecycle/state variant
  listed above is part of the **current** `GameEvent` set (§4.4) — not
  pending additions; every ack carries `command_id` and the post-transition
  authoritative `version`; same-payload replay returns the stored ack
  (§8.2). No per-command ack variant exists beyond the three payload-
  carrying ones plus the generic one.
- **Affected documents / criteria:** this doc §4.3 (command table + ack
  table), §4.4 (ack contract + envelope), §6.1/§6.4 (event set, fan-out),
  roadmap P3-M2 (event set + ack-shape tests + client-state tests),
  ADR-0006 D-1 at its next revision.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (commit ref `0a3ddab`). Acks without a generic variant leave six accepted
  commands with no distinguishable ack, and acks without `command_id`/
  `version` leave the client unable to correlate an ack or trust its version
  (§4.4); events without the variants above leave subscribers unable to react
  to any outcome except a move.

### D-3. Deferred domain types (`GameSummary`, `GameRecord`, `ConnectionId`)

- **Current state:** `chess-models/src/lib.rs` documents these three types as
  "deliberately deferred" without milestone or ownership assignments.
- **Resolution (approved 2026-12-15):**
  - `GameSummary` — **`chess-models`** (application DTO); needed by the P4
    lobby (listing a game's public state without full move history). Not
    needed at P3-M2/P3-M3; its repository method (`list_open_games`) is
    deferred with it (Stage 3.0 — §7.2, D-9).
  - `GameRecord` — **`chess-models`** (persistence read-model DTO); needed by
    **P3-M3** (repository read path returning the durable game record —
    §7.2 `load_game`/`load_active_games`).
  - `ConnectionId` — **`game-server`** (transport/session concern, §6.3/§6.4
    subscription bookkeeping); never a `chess-models` type because it is
    connection-scoped, not domain state. First consumer: P4 (subscriptions);
    ownership is fixed now regardless of milestone.
- **Compatibility:** no wire-format change — none of the three is a
  `chess-protocol` type. Crate-ownership additions are additive.
- **Affected documents / criteria:** this doc §2 (crate table), §7.2
  (Stage 3.0), roadmap P3-M3 (`GameRecord`) and P4 (`GameSummary`), ADR-0003
  §deferred-types note at its next revision.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), as assigned: each type's first consumer milestone decides its
  owning crate; `ConnectionId` is transport-scoped by definition. D-3 was
  approved together with ADR-0005 rev. 3 and D-6…D-10; approval of any of
  them does not approve this document as a whole or authorize P3-M3
  implementation.
- **Rev. 4 amendment (owner-approved 2026-12-16 — ADR-0005 §11, Decision A):**
  `GameRecord` is **unchanged** — it stays a `chess-models` type and still
  carries only `invitation_token_hash` / `invitation_token_encrypted`, never
  the plaintext. The recoverable creation result `CreatedGame { record,
  invitation_token }` is a **`game-server` repository-boundary** type, **not**
  a `chess-models` type and **not** a `chess-protocol`/wire type: it derives
  no `Serialize`/`Deserialize` and never crosses the wire (the registry maps it
  to `CommandAck::GameCreated`). D-3's crate-ownership rule is extended
  accordingly; no existing assignment is changed. This amendment authorizes no
  implementation.

### D-4. Protocol-version negotiation

- **Historical state at proposal time (2026-12-14/15 — superseded by the
  approval below and the P3-M2 implementation):** `chess.proto` carried
  `Version { major, minor }` on every `ClientMessage` (first frame) and
  every `ServerMessage`, with the rule "major mismatch ⇒ hard error, minor
  mismatch ⇒ informational"; round 22 recorded that "version negotiation
  logic lives in `game-server` (P3-M2)" as an implementation note. The
  negotiated values were not pinned anywhere and the pre-`ConnectionReady`
  behavior was unspecified.
- **Resolution (approved 2026-12-15; implemented at P3-M2):** pin the
  **original baseline** values **major = 1, minor = 0** (protocol **1.0**);
  validation is **per-frame, after upgrade-time authentication and before
  any command processing** (the upgrade already resolved the principal; a
  version check does not authenticate). The full first-frame sequence is
  pinned normatively in §4.5 rules 6–7 (Stage 2.6); this decision records
  the same ordering:
  - **Undecodable first frame** (not a valid Protobuf `ClientMessage`):
    close immediately, **no `Error`** — there is no `request_id` to
    correlate with and a malformed frame is not trusted enough to parse.
  - **Absent `protocol_version`** on the first frame: treated as **major 0**
    ⇒ mismatch (no silent default).
  - **Major mismatch:** `Error (PROTOCOL_VERSION_UNSUPPORTED,
    major_mismatch)` + close; terminal (§10). Subsequent frames are
    version-checked the same way.
  - **Major match + minor mismatch:** **accepted** — the server processes
    the minor features it knows and logs the skew informationally; no
    negotiation round-trip.
  - **Decodable + version-valid frame:** normal command processing (§4.2
    rules, §8.2 pipeline) — no application command executes before
    compatibility is validated, because the check sits ahead of the
    pipeline itself.
  - **Pre-`ConnectionReady` application frame:** upgrade-time authentication
    has already established the principal, so a valid application frame
    sent before the client reads `ConnectionReady` is **validated and
    processed normally** — nothing is queued, and no unvalidated command
    enters the pipeline. `ConnectionReady` still precedes the ack on the
    wire; the ordering guarantee that is *not* server-enforced is the
    client contract — a client waits for `ConnectionReady` before sending
    anything (§4.5 rule 7, §6.6).
  - A client that only supports major 1 talks to the server with no
    renegotiation handshake — the version fields are carried on every frame,
    so no separate negotiation round-trip exists.
- **Baseline vs current version:** D-4 pinned the **original 1.0 baseline**
  (major 1, minor 0). The approved additive changes of D-1 (the
  `CancelGame` command variant) and D-2 (the generic `CommandAccepted` ack,
  lifecycle event variants, ack `command_id`/`version` fields) landed at
  P3-M2 (completed 2026-12-15); **together** they account for the §4.5
  rule 3 minor-version bump from 1.0 to 1.1, so the **current pinned
  protocol version is major 1, minor 1** (`PROTOCOL_MINOR = 1`, P3-M2
  implementation record). Version 1.0 remains the historical baseline only;
  the negotiation and compatibility behavior below is unchanged.
- **Compatibility:** none — the mechanism already exists in the wire format;
  this pins the baseline values and the behavior. Any future additive change
  is a minor bump (1.x); a breaking change is major 2.
- **Affected documents / criteria:** this doc §4.5 (rules 6–7), roadmap
  P3-M2 (version check + close behavior tests, incl. the undecodable-frame
  and absent-version cases), ADR-0006 D-1 at its next revision.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (commit ref `0a3ddab`). Pinning the original 1.0 baseline (major 1 /
  minor 0) and the post-authentication, per-frame check closes the last
  unspecified protocol behavior without new wire format; the current
  protocol version is **1.1** after the approved additive D-1/D-2 bump
  (above).

### D-5. P3-M2 invitation-token scope

- **Current state:** §9.6 fixes the token *shape* (P3-M1) and defers
  issuance/verification/consumption to P3-M2, but the P3-M2 scope/acceptance
  criteria did not yet bound it: token entropy floor vs recommendation,
  wire representation, the "hash-only persistence" wording that conflicted
  with the P3-M2 "no persistence" exclusion, expiry semantics, and the
  failed-assignment/concurrency test matrix were all unspecified.
- **Resolution (approved 2026-12-15; bounded P3-M2 scope):**
  - **Entropy:** ≥128 bits CSPRNG floor (contract, §9.6); **recommend 256
    bits** for issuance (no documented constraint justifies the floor); the
    §9.6 hashing contract (Stage 2.6) specifies **32 random bytes (256
    bits)** from a CSPRNG.
  - **Representation:** **URL-safe base64 without padding** for shareable
    join links (§9.6, Stage 2.6); the `JoinGame` wire field stays a string
    (§4.2) — the wire-format token shape is unchanged (approved §14 #5).
  - **Storage boundary:** P3-M2 defines and enforces the **hash-only storage
    boundary shape** — the persistence-facing layer stores and compares
    **SHA-256 digests over the raw 32 decoded token bytes**, under the
    fixed domain-separation prefix `"chess.invitation-token.v1"` (32-byte
    stored digest; §9.6, Stage 2.6); no plaintext column, no plaintext in
    logs or errors. The in-memory dev/test store keeps hashes only.
    **Stage 2.7 amendment (§8.8):** the boundary admits exactly one
    recovery-only element — an encrypted token column (ciphertext under a
    server-managed data key) so a lost `CreateGame` ack is replayable as a
    **semantically identical ack** (§8.8, Stage 2.8), including after a
    restart; plaintext is still never
    stored and join verification remains hash-only. **Durable** hash-only
    persistence (migration + repository) is **P3-M3**;
    P3-M2 adds no persistence mechanism and no Redis. A slow password hash
    (argon2/bcrypt) is **not** used: the input is uniformly random 256-bit
    entropy, not a human-chosen secret, so there is nothing to brute-force
    (§9.6).
  - **Binding — bearer, game + seat (§9.6, Stage 2.6):** the token is a
    **bearer join secret** bound to its `game_id` and the seat/join
    operation; *possession* authorizes an otherwise eligible authenticated
    **unseated** player to claim the seat the game leaves free (the creator's
    chosen color decides which, §5.2). Binding is **not** to a recipient
    `PlayerId` — issuance at `CreateGame` precedes any invitee and the wire
    format has no recipient field. Wrong-seat is **not a distinct
    rejection**: while `WaitingForPlayers` there is exactly one free seat,
    so any eligible unseated presenter takes it; a presenter already seated
    (or two seats taken) hits the ordinary seat rules (`SEAT_TAKEN` /
    `GAME_FULL` / lifecycle `GAME_NOT_ACTIVE`), and a **failed seat
    assignment does not consume a valid token**. Presented for a *different*
    game ⇒ `invalid_invitation` (§9.6, no oracle).
  - **Single-use / atomicity:** consumption is atomic **with successful seat
    assignment** (§8.2 critical section): a join that fails validation or
    fails seat assignment must **not** consume a valid token; concurrent
    joins presenting the same token ⇒ exactly one winner, losers get
    `invalid_invitation`.
  - **Expiry:** "expired" = **lifecycle-bound invalidation** (game left
    `WaitingForPlayers`); no independent TTL at P3-M2 (§9.6 rev. 5
    clarification).
  - **No plaintext exposure:** compile-time guarantee (private inner value,
    no Serde, redacted Debug/Display — P3-M1, verified by trybuild fixtures);
    P3-M2 adds the **runtime audit** — `game-server` logs, errors, and
    snapshots never carry the plaintext token (same redaction hygiene as §9.2
    tickets).
  - **Separation from WS tickets:** invitation token = game-join secret
    (§9.6, membership authorization); WS ticket = transport credential
    (§9.2, upgrade-time identity). Never interchangeable; P3-M2 tests cover
    both paths without cross-consumption.
  - **Test matrix (P3-M2 acceptance):** invalid (unknown) / expired
    (lifecycle-bound) / replayed (second use) / wrong-game / wrong-seat
    (already-seated presenter ⇒ ordinary seat rules, token survives;
    unseated non-recipient presenter ⇒ takes the free seat — bearer
    semantics) / failed-assignment (token
    survives) / concurrent-consumption (exactly one winner).
  - **Boundaries:** approved in-memory dev/test infrastructure only
    (§9.3); durable hash persistence → P3-M3; real auth provider → P5;
    **no** Redis; acceptance criteria must not promise production readiness
    (real auth + production boundary protections remain deferred).
- **Compatibility:** none — no wire-format change (the `JoinGame
  invitation_token` string field exists since P3-M1); this bounds the
  server-side application logic.
- **Affected documents / criteria:** this doc §9.6 (rev. 5 clarifications;
  rev. 6 bearer-redemption model + hashing contract; Stage 2.7 bearer-
  wording reconciliation + §8.8 recovery-column amendment), roadmap P3-M2
  (scope + acceptance criteria + test matrix), ADR-0005 §persistence-
  boundary note at P3-M3.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (commit ref `0a3ddab`). The token's *shape and existence* are owner-approved
  (§14 decision #5, 2026-12-14); the P3-M2 *scope* items (bearer binding,
  hashing contract, test matrix) are now also approved.
- **Rev. 4 amendment (owner-approved 2026-12-16 — ADR-0005 §11, Decision A):**
  the **hash-only storage boundary is unchanged** — it governs **stored**
  values. The recoverable creation result (`CreatedGame.invitation_token`,
  §7.2/§8.8) and the registry's reconstructed `GameCreated` ack carry the
  plaintext token in **transient memory only** — never persisted, logged,
  echoed, or included in any snapshot/event. This is the same boundary as the
  P3-M2 registry's transient accepted-command ack cache: a stored plaintext
  would violate D-5; a transient in-memory ack does not. No cryptographic
  contract (envelope layout, AAD, key lifecycle, digest) changes. This
  amendment authorizes no implementation.

### D-6. Durable ack representation (Stage 3.0)

- **Current state:** §4.4 requires a same-payload retry to return the
  **stored result** (the original accepted ack), before and after a restart,
  but the rev. 8 schema did not say *how* the ack is stored for commands of
  an existing game — and P3-M2 acks (`MoveAccepted`, `DrawClaimResult`,
  `CommandAccepted`) carry reconstructed data (SAN, FEN, draw reason) that a
  minimal column set could not reproduce.
- **Resolution (approved 2026-12-15; §7.3b):** add `game_commands.ack_payload TEXT NOT
  NULL` holding a **versioned JSON envelope** (`{"v": 1, …}`) serialized
  from the full accepted `CommandAck`. Rules: strict deserialization;
  unknown version ⇒ fail closed (`INTERNAL_ERROR`/`persistence`); the ack's
  `version` must equal `resulting_version` (defensive load check);
  `resulting_version` becomes `BIGINT NOT NULL` so accepted no-ops (processed
  draw claims) record the **unchanged** current version and
  `ack.version == resulting_version` always holds; `GameCreated` is **never**
  stored there — creation acks are reconstructed per §8.8 (normative
  security invariant + acceptance test that no stored ack payload contains a
  token).
- **Alternatives:** (a) store only distinguishing fields and re-derive the
  rest — fragile (FEN/SAN/reason derivation duplicates ack construction);
  (b) store serialized Protobuf — unstable across serializer builds and, for
  `GameCreated`, would store the plaintext token (§8.8 alternative 4);
  (c) re-run the command on replay — violates "return the *original* result".
- **Consequences / trade-offs:** one `TEXT` column; ack payloads are small
  (bounded by move data); JSON parse cost on replay is negligible; the
  version discriminator keeps future ack-shape changes forward-compatible.
- **Blocks P3-M3:** yes — the replay path cannot be implemented without a
  stored-ack representation.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), together with ADR-0005 rev. 3. No implementation is authorized
  by this approval; P3-M3 remains gated by the roadmap entry.

### D-7. Rejected-command policy (Stage 3.0)

- **Current state:** the rev. 8 `game_commands` schema carried
  `outcome ('accepted'|'rejected')` + `error_code`, implying rejected
  commands were persisted and replayable — which contradicts the P3-M2
  implementation (`RecordedCommand` records **accepted** commands only) and
  the §8.2 sequence (rejections return `Error`, never a stored ack).
- **Resolution (approved 2026-12-15; §7.3c):** **remove** `outcome` and `error_code`.
  Every recorded row is an accepted/processed command; a retried ordinary
  rejection is re-validated against current state (not persisted, not
  permanently replayable); accepted no-ops are persisted with the unchanged
  `resulting_version` (D-6). Persisting a `rejected` outcome (replayable
  rejections) is a **different semantic** — it would make a rejection an
  immutable recorded result — and requires a **new explicit owner decision**
  plus a stop for review before any schema or code change. Not proposed.
- **Alternatives:** (a) keep `outcome` and persist rejections — changes
  observable retry behavior and grows the store with unacknowledged-command
  noise; (b) keep the columns but never write `rejected` — dead schema,
  rejected; (c) P3-M2-parity removal (chosen) — zero behavior change,
  matches the implemented contract.
- **Consequences / trade-offs:** smaller table; replay store semantics
  exactly match P3-M2; a future rejection-replay feature is an additive
  decision, not a migration back.
- **Blocks P3-M3:** yes — the migration shape depends on this choice.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), together with ADR-0005 rev. 3. No implementation is authorized
  by this approval; P3-M3 remains gated by the roadmap entry.

### D-8. File-adapter CreateGame idempotency (Stage 3.0)

- **Current state:** §7.7 specified per-game documents but left CreateGame
  idempotency (a `create_requests` record with **no** `game_id` at receipt
  time) and post-restart token recovery unimplemented for the file adapter.
- **Resolution (approved 2026-12-15; §7.7):** add an index entry at
  `<data>/create_requests/<player_id>/<command_id>.json` mirroring the
  `create_requests` row (payload hash as lowercase hex, `game_id`,
  timestamp); creation runs under a per-`(player_id, command_id)` mutex:
  index lookup → in-memory generation → atomic game-document write →
  atomic index-entry write → ack after both writes. No multi-file
  atomicity is assumed: a crash between the two writes leaves an
  **unreachable orphan game document** (no index entry, no ack, no shared
  `game_id`) which restart recovery **quarantines** (never repairs); index
  entries are never deleted. UUID path components are validated (canonical
  lowercase-hyphenated) and rejected on mismatch. The §8.8 envelope, AAD,
  key lifecycle, fail-closed rules, and semantic-replay contract are
  **reused unchanged**; no plaintext is ever stored; the adapter remains
  single-process dev/test only.
- **Alternatives:** (a) one-file-per-creator index (all creates in one
  file) — serializes unrelated creators and rewrites the whole file per
  create; (b) embed creates in the game document only — lookup by
  `(player_id, command_id)` without a `game_id` would require scanning
  every game document; (c) two-phase journal — more machinery than the
  orphan-quarantine scheme needs at this scale. All rejected.
- **Consequences / trade-offs:** two files per created game; a bounded
  orphan-file risk (crash window) with a documented, safe quarantine path;
  lookup stays O(1) by key.
- **Blocks P3-M3:** yes — restart-recovery acceptance requires it.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), together with ADR-0005 rev. 3. No implementation is authorized
  by this approval; P3-M3 remains gated by the roadmap entry.

### D-9. Repository transaction ownership and method boundaries (Stage 3.0)

- **Current state:** the §7.2 trait sketch listed five methods including
  `record_command_result` and `list_open_games`, without stating which layer
  owns the state-dependent checks — leaving open the (incorrect) reading
  that the registry could validate against stale pre-lock state and record
  command results separately.
- **Resolution (approved 2026-12-15; §7.2):** the **repository owns the complete
  state-dependent transaction**: `commit_transition` executes the full §8.2
  sequence (idempotency lookups, row lock, membership/lifecycle/legality/
  expected-version checks against the locked row, atomic persistence of
  transition + move rows + command record + notification intent) and
  `create_game` owns the §8.8 transaction. `record_command_result` is
  **removed** (a command result outside its transition transaction breaks
  §8.4/§8.5 atomicity). `list_open_games`/`GameSummary` are **deferred to
  P4** (D-3). `load_active_games` is added for restart recovery (§7.7).
  With a durable store the in-memory registry becomes a post-commit
  projection/cache. `RepoError` maps to §10 (`persistence` subcode).
- **Alternatives:** (a) keep `record_command_result` as a separate call —
  allows a committed transition without its idempotency record (or vice
  versa); rejected; (b) caller-side checks with a thin persistence API —
  re-introduces the stale-state authorization hazard §8.3 exists to prevent;
  rejected; (c) ship `list_open_games` now — no P3 consumer, and `GameSummary`
  placement is a P4 decision (D-3); rejected.
- **Consequences / trade-offs:** slightly larger adapter methods (the whole
  sequence lives in SQL); the registry loses authoritative-store status (it
  already documents this direction); P4 lobby work is untouched by P3-M3.
- **Blocks P3-M3:** yes — the trait shape is the P3-M3.1 deliverable.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), together with ADR-0005 rev. 3. No implementation is authorized
  by this approval; P3-M3 remains gated by the roadmap entry.
- **Rev. 4 amendment (owner-approved 2026-12-16 — ADR-0005 §11, Decision A):**
  `create_game` now owns generation of **both** the new `GameId` **and** the
  invitation token (the caller supplies neither; `CreateGameRequest` carries no
  token/hash/game-id field) and returns `CreatedGame { record,
  invitation_token }` instead of a bare `GameRecord` (§7.2/§8.8). The
  repository still owns the whole §8.8 creation transaction (idempotency
  lookup, ID + token generation, §9.6 digest + §8.8 envelope, game row +
  creator seat + `create_requests` record, original-result recovery); a
  same-key/same-payload retry returns the **original** `game_id` **and the
  original token value** before and after a restart, and a different payload
  under the same key ⇒ `DUPLICATE_COMMAND`. The registry maps `CreatedGame` →
  `CommandAck::GameCreated`; the repository API does not depend on
  `registry::CommandAck`. Missing/invalid recovery key with durable recovery
  enabled ⇒ **fail closed**. The §8.8/§9.6 cryptographic contract is unchanged.
  This amendment authorizes no implementation (P3-M3.1b gate).
- **Rev. 11 amendment (owner-approved 2026-12-19 — §14A D-12):** the
  "notification intent" bundled in `Transition` is now concretely the
  **transactional outbox**: `commit_transition` inserts the outbox
  row(s) for the transition inside the same transaction as the transition
  state, move rows, and `game_commands` record (§8.2 step 11, §7.3d), and
  `create_game` inserts the version-0 `GameCreatedEvent` row inside the
  §8.8 creation transaction. The repository still owns the complete
  transaction and the method boundaries are unchanged (`record_command_result`
  still removed; `list_open_games` still deferred to P4). No plaintext
  token enters the outbox (§9.6). This amendment authorizes no
  implementation (P3-M3.2 gate).

### D-10. Raw payload-hash storage (Stage 3.0)

- **Current state:** `game_commands.payload_hash` and
  `create_requests.payload_hash` were `TEXT` with no encoding pinned, while
  `invitation_token_hash` was pinned to raw 32-byte `BYTEA` (Stage 2.8) —
  an inconsistency with no security meaning either way.
- **Resolution (approved 2026-12-15; §7.3a):** both columns become **`BYTEA NOT NULL
  CHECK (octet_length = 32)`** holding the raw canonical SHA-256 digest
  (existing `conv::payload_hash` canonicalization **unchanged** — only the
  storage representation moves). File adapter: lowercase hex (64 chars);
  equality = exact byte equality of decoded digests. No constant-time
  requirement (duplicate detection, not a security comparison).
- **Alternatives:** (a) keep `TEXT` with pinned hex encoding — workable but
  leaves two digest representations in one schema; (b) `BYTEA` everywhere
  (chosen) — one representation, DB-enforced length; (c) hashed-by-digest
  comparison via app code only — loses the DB length constraint.
- **Consequences / trade-offs:** migration rewrites two columns; file-adapter
  JSON gains a defined hex encoding; zero change to hashing behavior or
  duplicate-detection semantics.
- **Blocks P3-M3:** yes — the migration depends on the column type.
- **Approval status:** **approved** — owner decision recorded 2026-12-15
  (round 45), together with ADR-0005 rev. 3. No implementation is authorized
  by this approval; P3-M3 remains gated by the roadmap entry.

**Token-recovery scope (Round 50 correction).** The pre-Rev. 4 statement
"No architecture-level change to the token-recovery contract is proposed"
is superseded — but the pre-Rev. 4 architecture was **not** without token
recovery, and Round 49 did not invent it: **before rev. 4**, the existing
architecture already specified durable encrypted invitation-token recovery
and CreateGame idempotency (§8.8/§9.6; the D-6 `GameCreated`
reconstruction path); however, invitation-token generation was outside the
repository boundary, and the repository API did not own generation and
return of the token-bearing creation result. **After rev. 4**, the
repository generates both the `GameId` and the invitation token, returns a
transient `CreatedGame` result, and owns recovery of the original
token-bearing creation result on same-key/same-payload retries — including
after a restart, via the durable encrypted envelope — while the registry
constructs the external `GameCreated` acknowledgement. Round 49 changed
repository-API ownership and responsibility; the cryptographic contract is
unchanged. Two distinct things must not be conflated:

- **The cryptographic token contract is unchanged.** The 256-bit random
  token (§9.6), hash-only verification storage, the AES-256-GCM recovery
  envelope and key lifecycle (§8.8, approved via D-5), the existing AAD
  and key-version semantics, and fail-closed recovery behavior remain as
  approved. D-6 forbids storing `GameCreated` acks (exactly the §8.8
  reconstruction path); D-8 reuses the same envelope and key rules in the
  file adapter; no decision alters hashing, encoding, AAD, key
  provisioning, or fail-closed behavior.
- **The repository API and the responsibility for creation-result recovery
  have changed** (ADR-0005 rev. 4 §11; D-9 amended in place): the
  repository generates the `GameId` and invitation token; `create_game`
  returns a transient `CreatedGame { record, invitation_token }` (no
  `registry::CommandAck` dependency, no persistence serialization on the
  token-bearing result); a same-key/same-payload retry recovers the
  **original** token-bearing result — including after a restart, via the
  durable encrypted envelope; the registry constructs the external
  `CommandAck::GameCreated` ack from it. This is a repository-API and
  recovery-responsibility change — **not** merely a clarification of the
  cryptographic contract.
- **D-6…D-10 remain approved**, subject only to the explicit Round 49
  in-place amendments (multiplayer.md §14A D-3/D-5/D-9, approved
  2026-12-16 with ADR-0005 rev. 4); of D-6…D-10, only D-9 was amended,
  and nothing else in them changed.
- **D-11** records the durable pending draw-offer decision (§12;
  ADR-0005 rev. 4 §12).

### D-11. Durable pending draw-offer state (Round 49 / rev. 10)

- **Current state:** a pending draw offer (§5.5) was reconstructed only from
  in-memory state; a server restart silently dropped it, so a resyncing client
  could see a different offer view than the server held. The §6.2 snapshot
  already carried `pending_draw_offer`, but nothing made it durable.
- **Resolution (owner-approved 2026-12-16; ADR-0005 §12, §5.5 rule 10, §7.3):**
  the pending draw offer becomes **durable authoritative state**. The `games`
  row carries `pending_draw_offer_player_id UUID NULL` +
  `pending_draw_offer_created_at_version BIGINT NULL` with a pair `CHECK`
  (both set or both null) and a composite FK to
  `game_players(game_id, player_id)` (offerer must be seated; §7.3/§7.4).
  `GameRecord` gains `pending_draw_offer: Option<PendingDrawOffer>`; the
  repository maps both-null ⇒ `None`, both-set ⇒ `Some`. `created_at_version`
  is the game version **immediately before** the offer-creation bump. The offer
  is set/cleared **atomically** with the version bump and command record, and
  is reconstructed identically by `load_game`/`load_active_games` across a
  restart. The file adapter mirrors the same state in the game document
  (§7.7). **No new restart transition or version bump** — existing lifecycle
  and draw-offer version semantics (§5.5) are unchanged.
- **Alternatives:** (a) keep the offer in-memory only (restart drops it) —
  rejected: breaks snapshot/server agreement and the §6.2 durability contract;
  (b) a separate `pending_draw_offers` table — rejected: one nullable pair on
  `games` is simpler and the offer is 1:1 with the game; (c) a new
  lifecycle/version transition for offers — rejected: unnecessary churn.
- **Consequences / trade-offs:** two nullable columns + one FK + a pair CHECK
  on `games`; the file adapter gains the same fields and an offerer-is-seated
  write-path check (no real FK); P3-M3 acceptance tests offerer-is-seated and
  restart-reconstruction either way.
- **Blocks P3-M3:** yes — the schema and repository mapping are P3-M3.1b
  deliverables.
- **Approval status:** **approved** — owner decision recorded 2026-12-16
  (Round 49), together with ADR-0005 rev. 4 §12. No implementation is
  authorized by this approval; P3-M3.1b / P3-M3 remain gated by the roadmap
  entry.

### D-12. Transactional outbox notification intent (Round 55 / rev. 11)

- **Current state:** the "notification intent" in §7.2/§8.2 was an abstract
  in-transaction marker; the delivery mechanism — direct publish after
  commit versus a durable outbox — was undetermined, and the Round 55
  review raised the question as owner decision **OD-1**.
- **Resolution (owner-approved 2026-12-19; §7.3d, §7.3 schema):**
  **Option A — transactional outbox.** The transition and the notification
  intent are committed atomically in **one PostgreSQL transaction**:
  `commit_transition` inserts the outbox row(s) inside the §8.2 step-11
  transaction; `create_game` inserts the version-0 `GameCreatedEvent` row
  inside the §8.8 creation transaction. The new `notification_outbox`
  table (§7.3) carries: head-only claim (`ORDER BY version ASC, (kind =
  'snapshot')::int ASC, id ASC LIMIT 1 FOR UPDATE` — no `SKIP LOCKED`),
  fencing token (`claim_token`, returned by the claim `UPDATE` and validated
  by read-back before any registry mutation or enqueue), lease with post-lock
  server-time sampling, completion barrier (**Round 56 correction:** the mark
  is issued only when **every** eligible per-connection completion is
  `Written`/`Disconnected` and none is `Failed`, or when the eligible set is
  empty — **a single condition `N = ∅` under the lattice, R63-2**; the barrier
  **waits while any aggregate is non-terminal (`Pending` or `Failed`, R63-1)**, so
  a `Failed` recipient does **not** end the wait and the row is left
  **undispatched** for reclaim with a recomputed recipient set only when the wait
  bound expires or no retry lifts it — this supersedes the Round 55 "≥1 terminal
  completion" rule), empty-eligible-set rule (mark dispatched without
  delivery; no-loss proof in §7.3d), and per-connection initialization
  watermarks (§14B AM-4). AM-1 (terminal event before same-version snapshot),
  AM-2 (stale-snapshot rejection), and AM-4 (per-connection boundaries) are
  recorded in **§14B** and applied in §6.2/§6.4/§7.3d/§8.2/§8.8. The
  barrier-rule correction is a refinement of the Round 55 contract detail,
  **not** a change to OD-1 or to AM-1…AM-4; it is recorded in revision
  history and review-notes.md §52.
- **Alternatives:** (a) direct publish after commit (no outbox) — the
  intent can be lost on a crash between commit and publish, violating
  "durable before visible" (§8.5); rejected; (b) outbox with `SKIP LOCKED`
  scan-past-leased rows — unnecessary complexity at head-only scale and
  weaker ordering guarantees; rejected; (c) a durable event-log table
  (§6.5) — already rejected for the initial release (4-point rationale).
- **Consequences / trade-offs:** one additional table; delivery is decoupled
  from commit (the worker delivers after commit); client-side version
  deduplication (§6.2, AM-2) covers retry duplicates; the in-memory claim
  registry is process-local only (single-instance, R13) — all fencing is
  enforced in PostgreSQL.
- **Blocks P3-M3:** yes — the outbox schema and worker are P3-M3.2
  deliverables.
- **Approval status:** **approved** — owner decision recorded 2026-12-19
  (Round 55), together with ADR-0005 rev. 5 §13. No implementation is
  authorized by this approval; P3-M3.2 remains gated by the roadmap entry.

## 14B. Round 55 owner-approved amendments (AM-1…AM-4)

Recorded verbatim (owner-approved **2026-12-19**, Round 55; review-notes.md
§51). These are **amendments to the contract**, not new decisions; each is
applied in place below. No implementation is authorized by this recording.

- **AM-1 — Preserve strict terminal-event-before-authoritative-snapshot
  ordering.** Applied: §6.4 ordering guarantee; §7.3d (terminal transition
  inserts the event row and the snapshot row in one transaction; head-only
  claim ordering delivers the event row before the snapshot row becomes
  head); §8.2 step 11 (two rows in one transaction). **Round 56 note:** the
  decision text is unchanged; its application is **strengthened** — the
  ordering now also holds **per connection** (§6.4 per-connection ordering,
  §7.4 invariant), because the corrected completion barrier withholds the
  snapshot row until every eligible connection's event is terminal.
- **AM-2 — Approve monotonic snapshot version handling; reject stale
  snapshots.** Applied: §6.2 client contract amended in place — a `Snapshot`
  with `version < last_applied_version` is **discarded** as stale;
  `version >= last_applied_version` replaces local state and advances the
  watermark. This makes retry duplicates idempotent (§7.3d). AM-2 is an
  approved **amendment**, not a pre-existing rule.
- **AM-3 — Withdraw the special version-zero broadcast delivery proposal.**
  Applied: §8.8 version-zero outbox row note — the v0 `GameCreatedEvent`
  row is inserted atomically at creation, the eligible recipient set is
  empty at commit (no subscription exists yet), and the row is marked
  dispatched **without delivery**; the creator receives the token only via
  the private `CommandAck::GameCreated`. The withdrawal is recorded as a
  decision, not a text deletion: grep over `docs/` confirms no
  `version-zero|version 0 broadcast|sentinel|zero-version` text exists, so
  nothing is deleted. Version-zero semantics are unchanged (§6.1:
  `CreateGame` starts `version = 0`).
- **AM-4 — Approve per-physical-connection initialization boundaries and
  watermarks.** Applied: §6.4 per-connection initialization protocol —
  every physical connection is initialized on its own boundary (register →
  capture its own snapshot → establish its own watermark → enqueue initial
  snapshot → activate event delivery); a second device on an existing
  subscription gets its own boundary and does not block already-initialized
  connections; the §6.4 subscription-lifetime rule is unchanged (no
  persistent empty-audience subscriptions).

---

## 14C. Round 65 owner-approved amendment (OD-12 — lifecycle/result invariant)

Recorded 2026-12-20 (Round 65; review-notes.md **§60**). Like §14B this is a
contract **amendment**, recorded **within rev. 11 with no revision bump**,
following the Round 50/56/57/58/59/60/61/62/63 in-revision precedent. Unlike
§14B it introduces a **new owner-approved decision** rather than restating an
existing one: the identifier **OD-12** is taken because **OD-1** is the only
other entry in the register and `OD-2`…`OD-11` were never issued (the gap is
recorded in review-notes.md §60 and is not filled retroactively). **OD-1,
AM-1…AM-4, D-1…D-12, and the §14 decisions #1–#7 are unchanged and preserved
verbatim.** No implementation is authorized by this recording.

- **OD-12 — lifecycle/result invariant.** A game holds a non-`NULL` result
  **exactly when** its lifecycle is `Finished` **or** `Archived`:
  `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`.
  - `Finished` **requires** a result (§5.3).
  - The non-terminal states — `WaitingForPlayers`, `Ready`, `Active` — **require**
    `result IS NULL`.
  - **Archival is a post-finish transition that retains the original result.**
    It never creates a new result, never clears a result, and never changes a
    result; it moves the lifecycle `Finished → Archived` and stamps
    `archived_at` (§7.8). A retained `Archived` row therefore still satisfies
    the §7.3 `CHECK`.
  - The **result enum is unchanged**: `white_win`, `black_win`, `draw`,
    `cancelled` (§5.3). No new subcode, no new lifecycle state, no new
    transition other than the deferred archival (§5.1).
  - A **SQL constraint enforces** the relationship (§7.3 `games` `CHECK`), and
    the **application transition logic must preserve** the same invariant
    (§7.4, §8.2 step 10, §8.3).
- **Applied in place:** §5.1 (invariant paragraph and the `Archived`
  state-table row), §5.3 (result values), §7.3 (`games` `CHECK`), §7.4
  (invariant table), §7.7 (file-adapter corruption check), §7.8 (retention and
  archival), §8.3 (transaction-safety table); mirrored in `overview.md` §4 and
  §8 and in ADR-0005.
- **Not changed:** the §5.1 state machine and its transitions, the §4.3 command
  surface, the §4 protocol, the §5.3 result taxonomy, and §7.8 owner decision
  #3 (no automatic archival or deletion). Archival remains **not automated and
  not implemented** in the initial release.
- **Approval status:** **approved** — owner decision recorded 2026-12-20
  (Round 65). **No implementation authorized** by this approval; **no
  `Finished → Archived` transition is implemented here**, and P3-M3.2 remains
  gated by the roadmap entry.

---

## 15. Revision history

- **rev. 1** — original multiplayer proposal (per-game session actors,
  server-authoritative model).
- **rev. 2** — post architecture review (rounds 3–11): JSON envelope,
  three-version scheme, append-only operation-envelope log, FIDE §9.5.3
  penalty ledger, clocks, spectator coexistence, Redis scaling role.
- **rev. 3** (this document, 2026-12-13) — **Phase 2 consolidation.**
  Single authoritative contract: Protobuf protocol (§4), single game
  version + subscribe-then-snapshot sync (§6), relational persistence with
  transactional commits and DB-enforced invariants (§7–§8), auth
  abstraction (§9), typed error taxonomy (§10), single-instance deployment
  (§11). Clocks, penalty ledger, event log, Redis, and spectators removed.
  Crate boundaries fixed (§2): `chess-models` no longer depends on
  `chess-core`; new `chess-protocol` crate; all conversions in `game-server`.
  Supersedes ADR-0003 (→ rev. 2), ADR-0005 (→ rev. 2), ADR-0006 (→ rev. 3);
  adds ADR-0009. **Proposed — pending owner approval; no implementation
  authorized.** Round history: review-notes.md rounds 3–18.
- **rev. 4** (this document, 2026-12-14) — **Owner decisions recorded.**
  All seven §14 decisions approved by the owner (round 19): auth-provider
  deferral to P5 (#1), protoc pinning policy (#2), indefinite retention with
  no automatic archival or deletion (#3), creator color choice with White
  default (#4), separate single-use invitation token (#5 — new §9.6,
  `JoinGame` field §4.2, `invalid_invitation` subcode §10), dev/test-only
  guest sessions (#6 — §9.3), and axum-boundary operational limits (#7 —
  §11.1). Contracts updated accordingly (§4.2/§4.3/§4.6/§5.2/§7.8/§9.3/
  §9.5/§10/§11.1/§12/§13); ADR-0003 → rev. 3, ADR-0006 → rev. 4, ADR-0009
  → rev. 2; roadmap → rev. 4. **Proposed — pending owner approval of the
  architecture as a whole; no implementation authorized.** Round history:
  review-notes.md rounds 3–19.
- **rev. 5** (this document, 2026-12-14) — **Stage 2.5 documentation
  reconciliation (proposals; documentation only).** No production code,
  `.proto`, or generated protocol code changed. Changes: header/status
  reconciled (rev. 4's approval history preserved); §1.1 authority map updated
  (roadmap → rev. 5); §1.3 notes §14A is proposals; §5.1 adds the
  `CancelGame` rev. 5 note; §9.6 adds the P3-M2 scope clarifications
  (256-bit recommendation, URL-safe encoding, lifecycle-bound "expiry",
  storage-boundary shape vs P3-M3 durable persistence, failed-assignment
  non-consumption); §14 #5 Blocks note corrected (ADR-0003 rev. 3 / ADR-0006
  rev. 4 approved 2026-12-14, round 21); new **§14A — proposed owner
  decisions D-1…D-5** (CancelGame command, ack/event completeness, deferred
  domain types, protocol-version negotiation, P3-M2 token scope) — each with
  its approval status and compatibility implications. Roadmap updated to
  rev. 5 in lockstep (P3-M2/M3 scope + acceptance, revision history,
  cross-phase rules). Round history: review-notes.md rounds 3–19 + Stage 2.5.
- **rev. 6** (this document, 2026-12-14) — **Stage 2.6 protocol-contract
  consistency review (documentation only; proposals).** No production code,
  `.proto`, generated protocol code, or manifest changed. Changes: §1.1
  authority map (roadmap → rev. 6); new **§4.4 ack contract** — exactly one
  ack per accepted command, every ack carrying `command_id` +
  post-transition `version`; `GameCreated`/`DrawClaimResult` gain both
  fields (additive ⇒ 1.0 → 1.1 bump with the D-2 event set); rejected
  commands ack with `Error`; same-payload replay returns the **stored ack**
  (§4.2/§8.2); **§4.2 `GameEvent` envelope** carries `game_id` + `version`,
  payloads carry actor/transition fields only (§6.2/§6.4 fan-out boundary);
  **§4.5 rules 6–7** pin the first-frame validation sequence (undecodable
  frame ⇒ close with no `Error`; absent version ⇒ major 0; major mismatch ⇒
  terminal `PROTOCOL_VERSION_UNSUPPORTED`; minor mismatch accepted; pre-
  `ConnectionReady` frame processed, client contract forbids it);
  **§9.6** specifies **bearer** invitation redemption (bound to game +
  remaining seat; wrong-seat = ordinary seat rules, token not consumed on
  failed assignment) and the **hashing contract** (32 random bytes,
  URL-safe base64 without padding, SHA-256 over the raw decoded bytes under
  the `"chess.invitation-token.v1"` domain-separation prefix); **§14A D-2 /
  D-4 / D-5 updated in place** — ack + event fields, first-frame ordering,
  bearer binding + hashing — all still *proposed*. Roadmap → rev. 6 in
  lockstep (P3-M2/M3 scope + acceptance, cross-phase rules, revision
  history). **Proposed — pending owner approval; no implementation
  authorized.** Round history: review-notes.md rounds 3–25.
- **rev. 7** (this document, 2026-12-15) — **Stage 2.7 CreateGame
  idempotency and state-transition consistency review (documentation
  only; proposals).** No production code, `.proto`, generated protocol
  code, or manifest changed. Changes: new **§8.8 — CreateGame idempotency
  and ack recovery**: a `create_requests` record keyed by
  `UNIQUE (player_id, command_id)` (§7.3) plus the recovery-only
  `games.invitation_token_encrypted` column (AES-256-GCM under one
  server-managed data key) so a same-command retry replays the original
  `GameCreated` ack — including the plaintext token — **byte-for-byte,
  before and after a restart**, without weakening the hash-only
  verification contract (§4.2/§4.3/§7.3/§7.4/§8.1/§8.2/§9.6/§10/§14A D-5);
  **draw-decline semantics fixed** — decline clears `pending_draw_offer`
  and increments the version by exactly 1, published as
  `DrawOfferResponded { accepted: false }`, with stored-ack retries
  (§4.3/§5.5 rule 9/§6.1); **terminal move result delivery pinned** — the
  authoritative `Snapshot` at the terminal `MoveApplied`'s version follows
  it to every subscription, and the snapshot is the sole authoritative
  source of `result`; no result field is added to `MoveApplied` (§4.4/
  §6.2/§6.4); **§9.6 bearer-wording residue reconciled** (the rev. 5
  "presenting player is not the one being seated" clause marked superseded
  by the rev. 6 bearer model) and the **domain-separation wording
  corrected** (cross-domain-confusion resistance; collision resistance
  remains a SHA-256 property); stale `§8.2 steps 3, 6` cross-references
  corrected to steps 3, 5 (§8.1/§10). Roadmap → rev. 7 in lockstep
  (P3-M2/M3 scope + acceptance, cross-phase rules, revision history).
  **Proposed — pending owner approval; no implementation authorized.**
  Round history: review-notes.md rounds 3–26.
- **rev. 8** (this document, 2026-12-15) — **Stage 2.8 invitation-recovery
  cryptography and idempotency-contract finalization (documentation only;
  proposals).** No production code, `.proto`, generated protocol code, or
  manifest changed. Changes: **§8.8 encryption envelope pinned** —
  `games.invitation_token_encrypted` is a 61-byte `BYTEA` envelope
  `key_version (1) || nonce (12, CSPRNG, 96-bit) || ciphertext (32) ||
  tag (16)`, AES-256-GCM, with AAD binding the ciphertext to `game_id` +
  creator `player_id` + `command_id` + key-version byte (reconstructed at
  decryption, not stored); **key lifecycle normative** — externally
  provisioned, stable across restarts, never silently replaced at startup,
  fail-closed on missing/invalid key when durable recovery is enabled,
  never in the database or logs, backup/recovery an operator
  responsibility, rotation deferred but enabled by the key-version byte,
  and the honest boundary stated (AES-GCM does not protect against
  compromise of both the database and the key; single-instance
  deployment); **digest representation pinned** —
  `invitation_token_hash` is `BYTEA NOT NULL CHECK (octet_length = 32)`
  (§7.3), raw SHA-256 output at rest, with the explicit §9.6 verification
  procedure (decode → 32-byte length check → prefixed SHA-256 →
  constant-time fixed-size compare → raw token never stored/logged);
  **"byte-for-byte" replay wording replaced by the semantic replay
  contract** — identical `command_id`, creation `version = 0`, `game_id`,
  and `invitation_token` *value*; serialized bytes not guaranteed; outer
  `request_id` reflects the current request (§4.1/§4.2/§4.3/§4.4/§7.3/
  §8.8/§9.6/§14A D-5); wire-byte replay evaluated and rejected (§8.8
  alternative 4). Roadmap → rev. 8 in lockstep (P3-M2/M3 scope +
  acceptance, revision history); ADR-0005 reference note updated.
  **Proposed — pending owner approval; no implementation authorized.**
  Round history: review-notes.md rounds 3–27.
  *(**Stage 2.9 amendments, 2026-12-15 — within rev. 8:** AAD
  creator-identity reconstruction pinned to `create_requests.player_id`
  with fail-closed consistency checks and a byte-for-byte AAD-identity
  requirement (§8.8); encrypted-token retention coordinated with the
  `create_requests` idempotency record and the semantic-replay
  guarantee, redemption validity distinguished from recovery
  retention (§7.3/§7.8/§8.8, roadmap P3-M3 scope/acceptance); stale
  live rev. 7 references updated to rev. 8 and `BYTEA(32)` notation
  corrected. Round history: review-notes.md round 28.)*
- **rev. 9** (this document, 2026-12-15) — **Stage 3.0 P3-M3 persistence
  design finalization (documentation only; proposals).** No production code,
  `.proto`, generated protocol code, or manifest changed. Changes:
  **§7.2 repository trait finalized** — four methods (`create_game`,
  `load_game`, `load_active_games`, `commit_transition`), repository owns the
  **complete state-dependent transaction** (§14A D-9), `record_command_result`
  removed, `list_open_games`/`GameSummary` deferred to P4, registry becomes a
  post-commit projection, `RepoError` mapped to §10; **§7.3 schema finalized**
  — `game_commands.payload_hash`/`create_requests.payload_hash` become raw
  `BYTEA(32)` (§7.3a, D-10), `resulting_version BIGINT NOT NULL`,
  `ack_payload TEXT NOT NULL` versioned-JSON durable ack (§7.3b, D-6),
  `outcome`/`error_code` removed with recorded rows = accepted/processed
  commands only (§7.3c, D-7); **§7.4 invariants added** — ack↔version
  consistency, accepted-only rows, no-token-in-stored-ack, `BYTEA` length;
  **§7.7 file-adapter CreateGame idempotency pinned** — per-creator index at
  `<data>/create_requests/<player_id>/<command_id>.json`, ordered writes
  (game document → index entry), orphan-document quarantine, no multi-file
  atomicity, mutex-serialized creates (§8.8 file-adapter form, D-8);
  **§8.2 step 11 updated** — atomic persistence of transition + moves +
  command record (ack payload + `resulting_version`), stored results
  reconstructed per §7.3b/§8.8; stale step cross-references fixed;
  **§12.1 P3-M3 acceptance requirement added** — real-PostgreSQL integration
  tests (concurrent same-key creates, payload conflicts, stale/identical
  retries, rollback, `23505`/`40P01`/`40001`, atomic persistence, restart
  recovery, token recovery + key-unavailable fail-closed; mocks never prove
  PG semantics); **§14A** — header updated, D-3 expanded (milestone
  assignments, D-9 linkage, non-implication note), **new proposed decisions
  D-6…D-10** (durable ack representation; rejected-command policy;
  file-adapter CreateGame idempotency; repository transaction ownership and
  method boundaries; raw payload-hash storage), each with alternatives,
  trade-offs, and a P3-M3 blocking statement, plus the explicit statement
  that **no architecture-level token-recovery change is proposed**.
  **D-1/D-2/D-4/D-5 remain approved; D-3 and D-6…D-10 remain proposed;
  this document remains Proposed — pending owner approval; no implementation
  authorized.** ADR-0005 → rev. 3 (Proposed) in lockstep; roadmap → rev. 9
  in lockstep (P3-M3 milestone breakdown M3.0–M3.5, revision history).
  Round history: review-notes.md rounds 3–41.
  *(**Round 42 status reconciliation, 2026-12-15 — within rev. 9:** stale
  status wording corrected — §14A D-1/D-2/D-4/D-5 shown as approved
  (2026-12-15, ref `0a3ddab`) in current normative text (§4.3 ack table +
  event-set note, §4.4 ack contract + envelope-normalization note, §14A
  header, sections list, §1.3 status update); `CancelGame`
  added to the §4.3 operation-surface table and its §4.2 proto-sketch
  comment corrected; §2 crate table no longer lists game-summary/DTO
  responsibilities as established (`GameRecord`/`GameSummary`/
  `ConnectionId` placements marked as proposed D-3); §7.2 `GameRecord`
  marked proposed. No technical substance of D-3 or D-6…D-10 changed; no
  code, dependencies, migrations, schemas, or `.proto` files touched.
  Round history: review-notes.md round 42.)*
  *(**Round 43 protocol-decision reconciliation, 2026-12-15 — within
  rev. 9:** §14A D-1/D-2/D-4 pre-decision snapshots relabeled historical,
  resolutions relabeled "approved 2026-12-15; implemented at P3-M2", and
  implementation-status bullets added — `CancelGame` present in the
  protocol surface and server; the current ack set is
  `GameCreated`/`MoveAccepted`/`DrawClaimResult`/`CommandAccepted` and the
  lifecycle variants are part of the current `GameEvent` set (§4.4); D-4
  pinned the **original 1.0 baseline** and the **current pinned protocol
  version is 1.1** (`PROTOCOL_MINOR = 1`) after the approved D-2 additive
  bump. Decision statuses unchanged (D-1/D-2/D-4/D-5 approved; ADR-0005
  rev. 3, D-3, D-6…D-10 proposed); no technical contract or
  implementation changed. Round history: review-notes.md round 43.)*
  *(**Round 45 owner-approval record, 2026-12-15 — within rev. 9:** the owner
  approved **ADR-0005 rev. 3** together with §14A **D-3** and **D-6…D-10**
  (documentation only). Recorded here and in ADR-0005, the implementation
  roadmap (P3-M3 gate/dependencies/M3.0/approval list), and review-notes
  round 45. All §14A decisions D-1…D-10 are now approved. No technical
  substance of D-3 or D-6…D-10 changed; the overall document architecture
  remains **Proposed** pending separate owner approval, and **no
  implementation is authorized** — the roadmap P3-M3 gate still applies.
  Round history: review-notes.md round 45.)*
  *(**Round 46 notation/reference correction, 2026-12-16 — within rev. 9:**
  the §1.3 rev. 9 summary's live `BYTEA(32)` shorthand corrected to the
  approved D-10 representation `BYTEA NOT NULL CHECK (octet_length(...) =
  32)`, matching the §7.3 DDL; equivalent notation corrections in
  ADR-0005 §5, roadmap M3.2, and the Round 45 record, and the ADR-0003
  authoritative-contract reference updated rev. 8 → rev. 9. Documentation
  only; no decision, schema, or technical contract changed; all approval
  statuses and the P3-M3 implementation gate are unchanged. Round history:
  review-notes.md round 46.)*
- **rev. 10** (this document, 2026-12-16) — **Round 49: P3-M3 persistence-
  contract amendments (documentation only; owner-approved 2026-12-16 —
  ADR-0005 rev. 4).** No production code, `.proto`, generated protocol code,
  manifest, lockfile, SQL, or CI changed. Two owner-approved amendments are
  recorded, both captured in **ADR-0005 rev. 4 §11/§12**:
  - **Decision A — repository-generated `GameId` + recoverable `CreateGame`
    result (ADR-0005 §11).** The **repository** generates the new `GameId`
    **and** the invitation token; `CreateGameRequest` carries neither.
    `create_game` returns `CreatedGame { record, invitation_token }` (§7.2)
    instead of a bare `GameRecord`; the registry maps it to
    `CommandAck::GameCreated`. A same-key/same-payload retry returns the
    **original** `game_id` **and original token value** before and after a
    restart; different payload under the same key ⇒ `DUPLICATE_COMMAND`;
    missing/invalid recovery key with durable recovery enabled ⇒ **fail
    closed**. The §8.8/§9.6 cryptographic contract is **unchanged**; the
    plaintext token lives only in transient memory. Recorded in §7.2, §8.8,
    §9.6, and §14A **D-3/D-5/D-9 in-place amendments**.
  - **Decision B — durable pending draw-offer state (ADR-0005 §12).** The
    pending draw offer becomes **durable authoritative state**: `games` gains
    `pending_draw_offer_player_id` + `pending_draw_offer_created_at_version`
    (pair `CHECK` + composite FK to `game_players`, §7.3/§7.4); `GameRecord`
    gains `pending_draw_offer`; set/cleared atomically with the version bump
    and reconstructed identically across a restart (§5.5 rule 10, §6.2, §7.5,
    §7.7, §8.2 step 11). **No new restart transition/version**; existing
    lifecycle and draw-offer version semantics unchanged. Recorded in §5.5,
    §6.2, §7.2–§7.7, §8.2, and **new §14A D-11**.
  Cross-cutting decisions preserved verbatim: D-3, D-5, D-6, D-7, D-8, D-9,
  D-10; invitation-token hash-only verification; the AES-256-GCM envelope /
  AAD / key-version / fail-closed lifecycle; existing lifecycle/draw-offer
  version semantics; the PostgreSQL isolation/transaction contract. **No
  P3-M3.1 acceptance** — the roadmap **P3-M3.1b** entry is the implementation
  gate; the overall document architecture remains **Proposed** pending
  separate owner approval. ADR-0005 → rev. 4 in lockstep; roadmap → rev. 10
  in lockstep (P3-M3.1b, revision history). Round history: review-notes.md
  round 49.
  *(**Round 50 reconciliation, 2026-12-16 — within rev. 10:**
  documentation-only reconciliation after Round 49: §5.5 rule 8's
  `created_at_version` wording clarified to the version **immediately
  before** the accepted `OfferDraw` transition's bump (matching ADR-0005
  rev. 4 §12); the §14A D-6…D-10 area's superseded "no architecture-level
  change to the token-recovery contract is proposed" statement replaced
  with the Round 50 correction (crypto contract unchanged; the repository
  API and recovery responsibility changed by ADR-0005 rev. 4 §11 / D-9
  amendment — `CreatedGame { record, invitation_token }`, original-token
  recovery including after restart; D-6…D-10 remain approved subject only
  to the in-place D-3/D-5/D-9 amendments); live companion references in
  overview.md, ADR-0003, ADR-0006, and ADR-0009 reconciled from rev. 8/
  rev. 9 to rev. 10 (historical references preserved); the overview §10
  decision-index rows aligned with the roadmap ADR status snapshot
  (ADR-0005 rev. 3/rev. 4 and ADR-0009 rev. 2 Approved — the latter
  recorded as approved in round 29, ref `0a3ddab`). Documentation only;
  no decision, schema, or technical contract changed; all approval
  statuses and the P3-M3.1b/M3.2 implementation gates are unchanged.
  Round history: review-notes.md round 50.)*
- **rev. 11** (this document, 2026-12-19) — **Round 55: P3-M3.2
  persistence/outbox contract finalization (documentation only;
  owner-approved 2026-12-19).** No production code, `.proto`, generated
  protocol code, manifest, lockfile, SQL, or CI changed. One owner decision
  and four owner-approved amendments are recorded:
  - **OD-1 / D-12 — transactional outbox notification intent
    (ADR-0005 rev. 5 §13).** The notification intent becomes a transactional
    outbox: `commit_transition` inserts the outbox row(s) inside the §8.2
    step-11 transaction; `create_game` inserts the version-0
    `GameCreatedEvent` row inside the §8.8 creation transaction. New
    **§7.3d** defines the schema (`notification_outbox` — the sixth table),
    head-only claim ordering, fencing token/lease protocol, completion
    barrier, empty-eligible-set rule, and non-claims. New **§14A D-12**;
    **D-9 amended in place** (rev. 11 bullet).
  - **§14B — AM-1…AM-4 (owner-approved 2026-12-19).** AM-1: strict
    terminal-event-before-snapshot ordering (§6.4 guarantee, §7.3d, §8.2
    step 11 two-row insert). AM-2: monotonic snapshot handling with stale
    rejection (§6.2 client contract amended in place). AM-3: withdrawal of
    the version-zero broadcast delivery proposal (§8.8 note; recorded as a
    decision, no text deletion). AM-4: per-physical-connection
    initialization boundaries and watermarks (§6.4 protocol).
  Cross-cutting content preserved verbatim: the §8.2 sequence steps 1–10
  and 12; §8.4 isolation/retry/`23505` recovery; §8.5 atomicity; the
  §8.8/§9.6 cryptographic contract; D-1…D-11 (D-9 amended in place per its
  rev. 11 bullet); the §6.3 subscribe-then-snapshot race mechanism; the
  §6.4 subscription-lifetime rule; R13 single-instance process-local
  locking assumptions. **No P3-M3.2 implementation authorized** — the
  roadmap P3-M3.2 entry and `docs/architecture/plans/
   p3-m3.2-postgres-outbox.md` remain the gates. ADR-0005 → rev. 5 in
   lockstep; roadmap → rev. 11 in lockstep. Round history: review-notes.md
   round 55 (§51).
- *(rev. 11, **Round 56 reconciliation**, 2026-12-19 — **within rev. 11, no
  revision bump.** Corrections to the Round 55 contract detail; no owner
  decision changed; documentation only.)* **Round 56 corrections
  (R56-1…R56-5):**
  - **R56-1 — completion barrier corrected.** The Round 55 rule "mark
    dispatched only when ≥1 per-connection completion is terminal" was
    **too weak**: with ≥2 eligible connections, one `Written` and one
    `Disconnected`/`Failed` could mark the row dispatched while an eligible
    connection never received the notification. Corrected rule: **mark
    dispatched iff the eligible set is empty, or every eligible connection is
    terminal (`Written`/`Disconnected`) and none is `Failed`.** Applied:
    §7.3d delivery bullet, §7.4 invariant rows, §14A D-12.
  - **R56-2 — per-connection ordering made explicit and the stale-worker
    analysis repaired.** The Round 55 claim that a stale worker "enqueues
    nothing stale because the registry write happens after the mark would
    have succeeded" was **withdrawn**: the registry write and enqueue
    precede the mark. The claim `UPDATE` now returns `claim_token`, which is
    **validated by read-back before any registry mutation or enqueue**; the
    enqueue is thereby fenced, not the mark. The ordering guarantee is stated
    at **both** the outbox-row level and the per-connection level (§6.4, §7.4
    new invariant row).
  - **R56-3 — `W_c` is the *delivered* watermark.** A connection marked
    `Written` for a terminal version's **event** row must remain eligible for
    the **same version's snapshot** row; defining `W_c` by applied version
    would exclude it, so the connection would apply the terminal event but
    never receive the authoritative snapshot carrying `result` (§4.4). This
    is a clarification inside existing decisions (AM-1/AM-4), not a new owner
    decision.
  - **R56-4 — per-connection delivery contract.** Each connection's queue is
    FIFO, drained one message at a time, every handle resolved exactly once;
    a write failure resolves `Failed` and **halts that connection's queue**
    until the earlier message resolves; close resolves all pending handles
    `Disconnected`. Applied: §6.4, §7.3d.
  - **R56-5 — the outbox is not an event log.** §6.5 gains an explicit
    clarification: the outbox stores **delivery** and recovery payloads, is
    keyed by delivery state, holds at most one event and one snapshot row per
    version, and has **no replay-from-outbox recovery path**. The §6.5 point-1
    reference to "§8.2 step 12" is corrected to the intent being inserted
    **inside** the transition transaction (step 11) with the in-memory state
    advancing at step 13. Canonical history remains `games` + `game_moves` +
    `initial_fen` (§7.5).
  Cross-cutting content preserved verbatim: OD-1, AM-1…AM-4 (§14A/§14B),
  the §8.2 transaction sequence, §8.4/§8.5, the §6.2 client contract, the
  §6.3 subscribe-then-snapshot race mechanism, the §6.4 subscription-lifetime
  rule, and R13 single-instance process-local locking. **No P3-M3.2
  implementation authorized.** Round history: review-notes.md round 56 (§52).
- *(rev. 11, **Round 57 reconciliation**, 2026-12-19 — **within rev. 11, no
  revision bump.** Corrections to the Round 56 contract detail; no owner
  decision changed; documentation only.)* **Round 57 corrections
  (R57-1…R57-2):**
  - **R57-1 — channel drain interface and writer contract made exact.** The
    Round 56 `take_all` wording is replaced by a three-operation interface —
    `push` (append under `L_game`), `take_one` (the writer takes exactly one
    message, no lock held), and `resolve_all(completion)` (resolve every queued
    handle exactly once) — and the nine-item per-connection writer contract is
    made explicit: obtain-one, in-flight isolation, success ⇒ `Written` and
    continue, failure ⇒ resolve `Failed` and **halt that connection's drain**
    (resume only on a retry install or close), successors stay queued and
    unresolved, the retry lands ahead of any successors (provably the sole entry
    under head-only claim, so no `push_front` is added), disconnect resolves
    in-flight + queued exactly once `Disconnected`, and cancellation/termination
    resolves in-flight + queued exactly once. Applied: §6.4 delivery contract,
    §7.4 invariant row; ADR-0005 §13; plan §3.2/§3.4.
  - **R57-2 — eligibility is the delivered watermark alone.** The Round 56
    "exclude a connection with a recorded terminal completion for the row being
    dispatched" rule is **withdrawn**. Eligibility is `E = { c : c registered
    AND W_c < V }` **alone**; a connection `Written` for a terminal version's
    event row still has `W_c = V - 1 < V` and remains in the retry set for
    **both** the event row (a duplicate deduplicated per AM-2) and the snapshot
    row. Duplicate-tolerant retry is the sole recovery path. The per-connection
    ordering invariant is enforced by head-only claim, the corrected barrier,
    and the writer halt — **not** by exclusion. Concrete per-connection
    operation sequences are added to the plan (§8.3a) and the test matrix is
    extended (plan §14). multiplayer.md carried **no** exclusion claim, so only
    the writer-drain wording in §6.4/§7.4 needed tightening.
  Cross-cutting content preserved verbatim: OD-1, AM-1…AM-4 (§14A/§14B), the
  §8.2 transaction sequence, §8.4/§8.5, the §6.2 client contract, the §6.3
  subscribe-then-snapshot race mechanism, the §6.4 subscription-lifetime rule,
  and R13 single-instance process-local locking. **No P3-M3.2 implementation
  authorized.** Round history: review-notes.md round 57 (§53).
- *(rev. 11, **Round 58 reconciliation**, 2026-12-19 — **within rev. 11, no
  revision bump.** Corrections to the Round 56/57 contract detail; no owner
  decision changed; documentation only.)* **Round 58 corrections
  (R58-1…R58-3):**
  - **R58-1 — retry ordering made implementable.** The "retry lands ahead of any
    successors" claim is **retracted**: ordinary FIFO `push` appends and never
    overtakes a queued successor. The invariant is made explicit and normative:
    **at most one outstanding outbox message per (physical connection, game
    subscription) channel**, enforced by head-only outbox claim, the completion
    barrier, and one message per `(row, connection)` per dispatch attempt — so a
    retry is the **sole** entry while its row's earlier message is unresolved or
    a successor is queued. The only two-message state is the concurrent-worker
    reclaim overlap (worker A enqueues, lease expires before completion, worker
    B reclaims and enqueues the duplicate), fenced by claim-token read-back and
    mark fencing, deduplicated per AM-2, FIFO-safe. The AM-4 init snapshot is
    the channel's **first frame**, preceding every outbox row message. No
    `push_front` or fourth channel operation is added. Applied: §6.4 delivery
    contract, §7.4 invariant row; ADR-0005 §13; plan §3.3/§3.4/§8.1/§8.3a.
  - **R58-2 — disconnection and writer termination distinguished.** A dropped
    `oneshot::Sender` proves only that the channel/writer is gone. **Actual
    physical disconnect** is the connection lifecycle removing the connection
    under `L_game` and resolving every queued and in-flight handle exactly once
    `Disconnected` — the only terminal-success case. An **unexpected writer
    cancellation or panic while still registered** resolves the in-flight handle
    `Failed` (non-terminal, blocks the mark) and leaves queued handles unresolved
    until the lifecycle (owner of the writer's join handle) restarts the writer
    or removes the connection. The all-eligible-terminal barrier is unchanged.
    Applied: §6.4 delivery contract, §7.4 invariant row; ADR-0005 §13;
    plan §3.3/§7.2/§8.3a/§9.2.
  - **R58-3 — writer wake-up defined race-free.** The channel carries internal
    `closed: bool` and a `wakeup: Notify` (guarded by the queue mutex; **not** a
    fourth public operation — the interface remains `push` / `take_one` /
    `resolve_all`): `push` enqueues under the mutex then notifies; the writer
    takes one message when present and otherwise blocks on the notification and
    re-checks; the close path sets `closed` under the mutex then notifies; the
    writer drains until the queue is empty before waiting, so one stored permit
    suffices and there is no lost-wakeup race. Applied: §6.4 delivery contract;
    ADR-0005 §13; plan §3.4.
  Cross-cutting content preserved verbatim: OD-1, AM-1…AM-4 (§14A/§14B) — AM-1
  and AM-4 applications *clarified*, not changed (R58-1/R58-3) — the §8.2
  transaction sequence, §8.4/§8.5, the §6.2 client contract, the §6.3
  subscribe-then-snapshot race mechanism, the §6.4 subscription-lifetime rule,
  and R13 single-instance process-local locking. **No P3-M3.2 implementation
  authorized.** Round history: review-notes.md round 58 (§54).
- *(rev. 11, **Round 59 reconciliation**, 2026-12-19 — **within rev. 11, no
  revision bump.** Correction to the Round 56/57/58 contract detail; no owner
  decision changed; documentation only.)* **Round 59 corrections
  (R59-1…R59-3):** the concurrent-worker reclaim overlap leaves the writer's
  failure transition incomplete — worker A's in-flight message can fail while
  reclaiming worker B's same-row duplicate is already queued, yet the Round 58
  rule halts the writer unconditionally and says it resumes only when a retry
  installs a new message; and the "queue is provably empty at retry time" claim
  is false in that interleaving.
  - **R59-1 — invariant wording made exact.** "At most one outstanding outbox
    message" distinguishes **queued** messages from the writer's **in-flight**
    message. Normal operation: at most one outstanding message per `(physical
    connection, game subscription)` channel. Concurrent-reclaim overlap: the
    same channel may additionally hold a bounded number of **same-row**
    duplicates (this bound is corrected by R60-2 below — there is **no finite
    maximum**). The bound is **per channel** — not per row, not per game. The
    AM-4 init snapshot remains the channel's first frame. FIFO and AM-1
    ordering are preserved. Applied: §6.4 delivery contract, §7.4 invariant
    row; ADR-0005 §13; plan §3.3/§3.4/§8.3.
  - **R59-2 — writer drain continuation after `Failed` (replaces the Round 58
    unconditional halt).** After resolving `Failed`, the writer takes the next
    message once via `take_one()` and compares its **outbox row identity**
    (`game_id`, `version`, `kind` — already carried on `OutboxMessage`; the
    failed identity is writer-local; no interface change, no fourth public
    operation): queue empty ⇒ effective halt (blocks on the wake-up notify,
    connection stays registered, next attempt lease-driven); same row identity
    ⇒ permitted same-row reclaim duplicate ⇒ write and continue; different row
    identity ⇒ legitimate successor of an already-dispatched row ⇒ write and
    continue (reachable only when the failed row's pair aggregate reached
    `Written` via another attempt); an impermissible successor cannot occur
    under head-only claim — a defensive assertion whose violation pushes the
    message back via `push()` (append) and halts. No busy loop. Applied: §6.4
    delivery contract, §7.4 invariant row; ADR-0005 §13;
    plan §3.3/§3.4/§7.2/§8.3/§8.3a/§9.2/§14.
  - **R59-3 — per-`(row, connection)` outcome aggregation at the barrier.**
    **Any attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒
    `Disconnected`; else `Failed`; else `Pending`.** A stale worker's `Failed`
    never overrides a peer's `Written`; a stale worker's mark attempt returns 0
    rows (token fencing); the writer records each resolution under the
    message's row identity so the barrier reads the aggregate. Applied: §6.4
    delivery contract, §7.4 invariant row; ADR-0005 §13; plan §3.3/§7.2/§14.
  Cross-cutting content preserved verbatim: OD-1, AM-1…AM-4 (§14A/§14B) — AM-1
  application *clarified*, not changed (the drain continuation preserves strict
  terminal-event-before-snapshot ordering under the reclaim overlap); the §8.2
  transaction sequence, §8.4/§8.5, the §6.2 client contract, the §6.3
  subscribe-then-snapshot race mechanism, the §6.4 subscription-lifetime rule,
  and R13 single-instance process-local locking. **No P3-M3.2 implementation
  authorized.** Round history: review-notes.md round 59 (§55).
- *(rev. 11, **Round 60 reconciliation**, 2026-12-19 — **within rev. 11, no
  revision bump.** Corrections to the Round 59 contract detail; no owner
  decision changed; documentation only.)* **Round 60 corrections
  (R60-1…R60-2):** the Round 59 aggregation rule stated *what* the barrier must
  read but not *how* independent completion receivers share per-`(row,
  connection)` outcomes — the independent `oneshot::Sender<Completion>` handles
  carry no shared history, so a stale worker's receiver could observe only its
  own `Failed`. And the Round 59 reclaim-overlap bound asserted a *bounded*
  number of same-row duplicates, which the architecture does not enforce.
  - **R60-1 — the aggregation rule gains a concrete shared mechanism.** A
    **process-local `PairCompletionRegistry` owned by the game's outbox
    dispatcher** (M3.2 scope), keyed by the outbox row's `UNIQUE
    (game_id, version, kind)` triple **plus** the physical connection identity,
    holding a `PairOutcome` lattice `Pending < Failed < Disconnected < Written`
    plus a `changed: Notify`. Seven normative rules: **(1) registration** — a
    `Pending` entry for every `c ∈ E` inside the claim step's `L_game` critical
    section **before** any `push`, as a **monotone merge that is a no-op over
    an existing entry**; **(2) reporting** — every resolving party (writer
    success/failure, drain continuation, `resolve_all`, and the R58-2
    cancellation-while-registered drop, recorded by the **connection
    lifecycle** that owns the writer join handle) calls `record(key, outcome)`
    under the registry mutex immediately after resolving, then notifies;
    **(3) merge** — the maximum over the lattice, **monotone and commutative**,
    so order is irrelevant and a stale `Failed` never lowers a peer's
    `Written`; **(4) barrier read** — a short mutex read per captured `c ∈ E`
    with **no other lock held**, waiting on `changed` while any aggregate is
    `Pending` (bounded by IC-9); an **absent entry is terminal** (unregistered
    ⇒ `Disconnected` per R58-2; registered ⇒ a peer already marked, cleanup
    (a) ran); *absent + registered + undispatched* **never arises** (asserted
    in tests); record **and** cleanup notify; **(5) attempt association** —
    the key is **attempt-agnostic**, per-attempt attribution stays in the
    durable `attempts` field and the claim-token history, and **no fencing is
    added on the record path** (the durable fence remains the token at the
    mark); **(6) cleanup** — (a) the marking worker removes that row's entries
    for **all** connections under `L_game` and notifies, (b) the disconnect
    critical section removes the disconnecting connection's entries under
    `L_game` (a reconnect is a new physical identity per AM-4), (c) lease
    expiry changes nothing, (d) cancellation records `Failed` and the entry
    persists until resolution or cleanup, (e) a restart leaves the registry
    **empty** with rows undispatched and reclaimable — **no durable state
    required**; a record racing a cleanup may re-insert a terminal entry that is
    never read and is removed when its row is marked; **(7) lock order**
    `L_game` → registry mutex → channel mutex, the registry mutex released
    before `push` and a **leaf** on the record path, acyclic, with **no lock
    held across any await or notify**. **No new `OutboxMessage` field, no
    schema change, and no fourth public channel operation** —
    `ConnectionChannel` remains exactly `push` / `take_one` / `resolve_all`.
    **Option B (durable / database-coordinated pair state) evaluated and
    rejected:** it would add a schema change (against **OD-1**), a
    transaction-ownership question (the writer resolves outside any DB
    transaction), retry/replay logic, cleanup, and write amplification, with **no
    correctness gain** — under R13 single-instance the only consumer of the
    aggregate is the in-process barrier and the durable source of truth is
    already the outbox row plus the claim token. A multi-instance migration (a
    P4 limitation) would replace the registry behind the **same barrier rule**.
    Applied: §6.4 delivery contract, §7.4 invariant row; ADR-0005 §13;
    plan §3.1/§3.3/§6.2/§7.2/§8.3/§9.2/§14.
  - **R60-2 — the reclaim-overlap bound corrected.** The "bounded number of
    same-row duplicates" claim is **corrected**: the architecture enforces
    **no finite maximum**. The count equals the number of dispatch attempts made
    while prior attempts are outstanding, and the worst case is **unbounded** (a
    stuck writer lets every lease expiry install another same-row duplicate).
    **Correctness is bound-independent** — every duplicate is FIFO-appended
    (never reordered), resolved **exactly once**, and merged by a monotone,
    order-independent merge, so any count yields the same aggregate, the same
    barrier outcome, and the same AM-1 ordering, with exactly **one** registry
    entry per `(row, connection)` regardless of attempt count. Bounding is
    **operational only**: lease length and worker count (IC-6), the barrier wait
    bound (IC-9), `attempts` alerting (IC-10), and — in P3-M4 — `send_timeout`
    and half-open detection. Applied: §6.4 delivery contract, §7.4 invariant
    row; ADR-0005 §13; roadmap P3-M3.2 gate;
    plan §3.3/§3.4/§8.3/§8.3a/§14.
  Cross-cutting content preserved verbatim: OD-1, AM-1…AM-4 (§14A/§14B) — AM-1
  application *preserved* (the ordering argument is now explicitly
  bound-independent); AM-2 application unchanged; **R13 single-instance /
  process-local limitation unchanged** (the registry is process-local and is not
  claimed to provide multi-instance safety); the §8.2 transaction sequence,
  §8.4/§8.5, the §6.2 client contract, the §6.3 subscribe-then-snapshot race
  mechanism, and the §6.4 subscription-lifetime rule. The **M3.2 ↔ P3-M4
  boundary is unchanged** (the registry is M3.2 scope). **No P3-M3.2
  implementation authorized.** Round history: review-notes.md round 60 (§56).

- **Round 61 corrections (2026-12-19 — documentation only, *within* rev. 11;
  no revision bump; no owner decision changed).** Two races inside the Round 60
  **contract detail** are closed in place, recorded in §6.4 (delivery contract),
  §7.3d (barrier), and the §7.4 invariant row, and mirrored in ADR-0005 §13, the
  roadmap P3-M3.2 gate, and
  `plans/p3-m3.2-postgres-outbox.md` §2.9/§3.1/§3.3/§3.4/§6.2/§7.2/§8.3a/§9.2/§14:
  - **R61-1 — the barrier wake-up protocol corrected (R62-1/R62-2 verified
    against Tokio 1.54.2).** The Round 60 claim that
    "record **and** cleanup notify, so no terminal transition is missed" is
    **necessary but not sufficient**. Exact `tokio::sync::Notify` semantics,
    **verified against Tokio 1.54.2** (`Cargo.lock`; the IC-5 verification step
    is discharged): `notify_waiters()` wakes **only waiters already created** at
    the call instant and performs **no wake-up and stores no permit** when none
    are; `notify_one()` wakes at most one waiter and otherwise stores
    **exactly one** permit; `changed.notified()` **creates** the `Notified`
    future and Tokio guarantees it receives every `notify_waiters()` call made
    **after creation**, even before it is polled or enabled; `Notified::enable()`
    requires a `Pin<&mut Notified>`, registers the future for **`notify_one()`
    only**, and is **not required** for `notify_waiters()`; a completed future is
    **fused** and cannot be reused; and there is **no `Notified::disable()`** —
    unregistration happens on **drop**. (The Round 61 wording "a `Notified`
    future is **not registered** until polled or `enable()` is called, and
    `disable()` unregisters it" is **withdrawn**.) A
    `record` or cleanup issued **between** a barrier's aggregate read and its
    would-be wait is therefore **lost**, and the barrier blocks until IC-9. The
    barrier now uses a **create-before-read** protocol: **create** and `tokio::pin!`
    a **fresh** `Notified` **before** the aggregate read, `enable()` it only when
    the strategy also uses `notify_one()` (optional for `notify_waiters()`),
    `await` it only while the aggregate is
    still `Pending` *(superseded by R63-1: the wait predicate is `N ≠ ∅` — any
    aggregate non-terminal, `Pending` **or** `Failed*), and **re-read after
    every wake-up** — the notify is an **edge hint** and the aggregate is the
    **authoritative state**. The Round 61 wait predicate is thus retained as
    historical text; the normative predicate is in §7.2 of
    `plans/p3-m3.2-postgres-outbox.md`. A notify
    issued **after the future is created and before the read** is received, and
    the read already observes the terminal state, so the iteration breaks without
    awaiting. `notify_waiters()` is **required**; `notify_one()` is **rejected** (one
    stored permit cannot serve N barrier waiters — the R58-3 single-permit
    channel argument does not transfer, because that notify has exactly one
    consumer per channel while `changed` has N barrier waiters). No lock is held
    across the create, the read, or the `await`. Rejected alternatives recorded:
    `notify_waiters()` alone (Round 60), `notify_one()` alone, a `watch`-based
    generation counter (equivalent but adds a reactive field, a per-read
    comparison, and a new invariant — **not adopted**), and tombstones.
  - **R61-2 — entry retirement corrected.** The Round 60 rule 6(e) allowance that
    a record racing a cleanup "may re-insert a terminal entry … removed when its
    row is marked" is **false for a marked row**: a row is marked **exactly
    once**, so cleanup (a) never runs again and a re-inserted entry would be a
    **permanent orphan**. `record` is corrected to **merge-if-present,
    drop-if-absent** (absent ⇒ dropped, no entry, no notify), and **registration
    is the sole creator of entries**. Absence means the pair was already retired
    by cleanup (a) (row marked) or cleanup (b) (connection unregistered), both of
    which already notified, so dropping loses **no wake-up and no information**.
    **No tombstones, no new field, no new lock, no lock-order change** — `record`
    stays a registry-mutex **leaf** and retirement keeps `L_game` → registry
    mutex. Each key is **created at most once and removed at most once** per
    process lifetime (a marked row is never re-registered; a different row is a
    different `version`/`kind` key; a reconnect is a **new physical identity** per
    AM-4, hence a new `ConnectionId`), which **proves** the registry is bounded by
    the number of **live** `(row, connection)` pairs. Rule 4's "absent ⇒
    terminal" and the invariant "*absent + registered + undispatched* never
    arises" remain sound.
   - **R61-3 — twelve required interleaving tests** are added to the plan's test
     matrix (§14, normative), each stating the expected registry state, barrier
     result, mark result, and cleanup result: (1) notify between the aggregate read
     and the would-be wait; (2) **notify after the `Notified` future is created but
     before the aggregate read** (R62-3 wording correction — the Round 61 wording
     "notify before waiter registration" is **withdrawn**, because a `Notified` is
     registered at **creation**, not at poll or `enable()`); (3) multiple
     barrier waiters observing one terminal transition (distinguishing
     `notify_waiters` from `notify_one`); (4) `Written` then stale `Failed` before
     mark; (5) `Written` → mark → cleanup → delayed stale `Failed` (record dropped,
     no orphan); (6) disconnect → cleanup → delayed writer/lifecycle report;
     (7) record racing **row** retirement, both lock-acquisition orders;
     (8) record racing **connection** retirement, both orders; (9) repeated late
     reports (N = 3/8/20) never recreate entries, registry size == live pairs;
     (10) a valid peer's `Written` visible until the mark decision; (11) no
     snapshot overtakes an unresolved terminal event for duplicate counts 2/3/8,
     no IC-9 timeout when all outcomes are known; (12) no handle or notification
     silently lost (exactly one resolution per taken handle, every retirement
     notifies, every wake re-reads, no `Notified` waiter left **created** after
     deciding).
  **Cross-cutting content preserved verbatim:** OD-1, AM-1…AM-4 (§14A/§14B) —
  both corrections are contract details of the Round 60 mechanism; the
  aggregation rule (R59-3), the registry key and lattice (R60-1), the
  registration rule, and the cleanup rules are unchanged in substance, only the
   "re-insert" allowance is withdrawn and the wake-up protocol is made race-free.
   **R13 single-instance / process-local limitation unchanged.** The **M3.2 ↔
   P3-M4 boundary is unchanged**. **No new IC** is introduced: IC-9 still bounds
   the barrier wait and its existing condition is preserved. **No P3-M3.2
   implementation authorized.** Round history: review-notes.md round 61 (§57).

- **Round 62 corrections (2026-12-19 — documentation only, *within* rev. 11;
  no revision bump; no owner decision changed; documentation only).** The Round 61
  barrier wake-up **protocol** had the right ordering objective but an invalid
  normative Rust example and an incorrect description of `tokio::sync::Notify`.
  The exact API is **verified against Tokio 1.54.2** (`Cargo.lock` pins it; the
  IC-5 verification step is discharged), and all wording is reconciled across
  §6.4, §7.3d, §7.4, ADR-0005 §13, the roadmap P3-M3.2 gate, and
  `plans/p3-m3.2-postgres-outbox.md` §2.10/§3.1/§3.3/§8.3a/§9.2/§14/§16:
  - **R62-1 — the Tokio 1.54.2 `Notified` contract corrected.** `Notified` is
    **`!Unpin`**, so `Notified::enable()` requires a `Pin<&mut Notified>`;
    `changed.notified()` **creates** the future, and Tokio guarantees it receives
    every `notify_waiters()` call made **after creation** even before the future is
    polled or enabled; `Notified::enable()` registers the future for
    **`notify_one()` only** and is **not required** for `notify_waiters()`
    wake-ups; a completed future is **fused** (later polls return `Ready`
    immediately) so it cannot be reused as a new wait; and there is **no
    `Notified::disable()`** — unregistration happens on **drop**. The Round 61
    claims that a `Notified` future "is not registered until polled or enabled"
    and that "`disable()` unregisters it" are **withdrawn**.
  - **R62-2 — the protocol renamed "enable-before-read" → "create-before-read".**
    Create and `tokio::pin!` a **fresh** `Notified` **before** the aggregate read
    on every iteration; `enable()` is retained only when the notification strategy
    also uses `notify_one()`, and is **not required** for `notify_waiters()`; a
    **fresh future per iteration** (or an explicit documented reset of the pinned
    future) replaces polling a completed future again; the authoritative aggregate
    is **re-read after every wake-up**; and **no registry mutex or other lock is
    held across the create, the read, or the await**. A notification before the
    read is harmless (the read observes the terminal state and the iteration
    breaks without awaiting); a notification between the read and the await is
    received because the future was created before the read; and the next
    iteration cannot reuse a completed future because it is fused. **The
    no-lost-wakeup guarantee is not weakened.**
  - **R62-3 — test-wording corrections and a new implementation-level test list.**
    The Round 61 R61-3 item (2) is rewritten from "notify before waiter
    registration" to "notification after future creation but before the aggregate
    read", and the plan §14 rows that said "registers via `enable()`" and
    "`disable()`" are rewritten (a `Notified` created **before** the read drops
    its future; one created **after** the notify captures the post-notify counter
    so the barrier reads `Written` and proceeds). **Ten planned-not-executed
    implementation-level tests** are added to plan §14: (1) notification after
    creation but before the read; (2) notification after the read but before the
    await; (3) multiple waiters awakened by one `notify_waiters()`; (4) a wake-up
    followed by a second wait using a fresh future; (5) a spurious/unrelated
    wake-up while the aggregate remains `Pending`; (6) a terminal aggregate
    discovered on the next read without awaiting; (7) cancellation while the
    waiter is enabled or awaiting; (8) no repeated polling of a completed
    `Notified` future; (9) no lock held across the await; (10) no IC-9 timeout
    when the aggregate is terminal and the notification is delivered.
  **Cross-cutting content preserved verbatim:** OD-1, AM-1…AM-4 (§14A/§14B) —
  the corrections are contract details of the Round 60 mechanism; the
  aggregation rule (R59-3), the registry key and lattice (R60-1), R60-2
  unbounded overlap, R61-1's race **conclusion**, R61-2
  merge-if-present/drop-if-absent retirement, the registration rule, and the
  cleanup rules are unchanged in substance, only the notification-lifecycle
  wording is corrected. **R13 single-instance / process-local limitation
  unchanged.** The **M3.2 ↔ P3-M4 boundary is unchanged**. **No new IC** is
  introduced: IC-9 still bounds the barrier wait and its existing condition is
  preserved. **No P3-M3.2 implementation authorized.**
  Round history: review-notes.md round 62 (§58).

- **Round 63 corrections (2026-12-19 — documentation only, *within* rev. 11;
  no revision bump; no owner decision changed).** The completion barrier's
  **wait condition** was inconsistent with the Round 56 rule that `Failed` is
  **non-terminal and blocks the mark**. Descriptions that said the barrier
  "`await`s only while the aggregate is still `Pending`" imply that a barrier
  observing `Failed` **exits the loop** — abandoning the row **before an
  overlapping retry** could merge `Written` into the same entry. Reconciled in
  §6.4/§7.3 above and in
  `plans/p3-m3.2-postgres-outbox.md` §3.1/§3.3/§6.2/§7.2/§8.3a/§10/§14:
  - **R63-1 — barrier wait predicate.** The barrier waits while **any aggregate
    is non-terminal (`Pending` or `Failed`)** — `N = {c ∈ E : A(c) ∈ {Pending,
    Failed}}` is non-empty (`N ≠ ∅`) — **not** "while the aggregate is still
    `Pending`". Four mutually exclusive states are now defined
    (`plans/p3-m3.2-postgres-outbox.md` §7.2, normative): **(1) satisfied** —
    `E` empty or `N = ∅` ⇒ attempt the fenced mark; **(2) waiting on `Pending`**
    ⇒ do not mark, keep waiting, bounded by IC-9; **(3) waiting on `Failed`** —
    all of `N` are `Failed` ⇒ do not mark, **keep waiting**, bounded by IC-9,
    for an overlapping attempt's `record` to merge `Written`/`Disconnected` into
    the **same** entry via the lattice max, moving that connection from `N` to
    `T` and notifying `changed` so the barrier wakes, re-reads and re-decides;
    **(4) wait bound exceeded (IC-9)** ⇒ `resolve_all(Failed)` on queued handles,
    then abort the dispatch cycle **without marking** — the row stays
    undispatched and reclaimable, the next claim recomputes `E` from the
    delivered watermark alone, and **no `Failed` aggregate is treated as a
    successful terminal completion**.
  - **R63-2 — one predicate, not two.** "Every eligible recipient terminal
    (`Written`/`Disconnected`)" and "none is `Failed`" are the **same** condition
    under the lattice `Pending < Failed < Disconnected < Written`: `Failed` is
    non-terminal, so `N = ∅` already excludes it. The historical two-clause
    phrasing is retained in place and annotated, not rewritten.
  - **R63-3 — no `Failed → Pending` reset.** Registration over an existing entry
    is a **no-op** (rule 1): over `Failed` it leaves `Failed`, over a terminal
    outcome it preserves it. This is **distinct** from the `record` path
    (R61-2: merge-if-present, drop-if-absent), so a retry never erases a prior
    outcome and a stale re-registration cannot mask a peer's `Written`.
  **Preserved:** OD-1, AM-1…AM-4; R13 single-instance/process-local limitation;
  the outcome lattice and monotone merge (R59-3, R60-1 rules 1–3); R60-1
  ownership and key shape; R60-2 unbounded overlap and bound-independent
  correctness; R61-1 wake-up race conclusion and R61-2 retirement; the R62
  **create-before-read** protocol (only its wait **predicate** changes); the lock
  order `L_game` → registry mutex → channel mutex; and the M3.2 ↔ P3-M4 boundary.
  **No new IC:** IC-9 still bounds the barrier wait, its existing condition
  ("the barrier must not hold `L_game` across the wait") is preserved, and no
  lock is held across the create, the read, or the `await`. No code, migration,
  dependency, protobuf, schema, or CI change; **no P3-M3.2 implementation
  authorized**. Round history: review-notes.md round 63 (§59).

- **Round 65 owner-approved amendment (2026-12-20 — documentation only,
  *within* rev. 11; no revision bump).** One new owner decision is recorded:
  **OD-12 — the lifecycle/result invariant** (`lifecycle_state IN (Finished,
  Archived) ⇔ result IS NOT NULL`); see **§14C**. Recorded within rev. 11
  following the Round 50/56…63 in-revision precedent. **OD-1, AM-1…AM-4,
  D-1…D-12, and §14 decisions #1–#7 are preserved verbatim.**
  - **Amended:** the invariant gains `Archived` as a second result-bearing
    state. `Finished` still requires a result; the non-terminal states
    (`WaitingForPlayers`, `Ready`, `Active`) still require `result IS NULL`;
    **archival is a post-finish transition that retains the original result**
    and never creates, clears, or changes one; the `result` enum is unchanged.
  - **Applied in place:** §5.1 (invariant paragraph and the `Archived`
    state-table row), §5.3 (result values), §7.3 (`games` `CHECK`), §7.4
    (invariant table), §7.7 (file-adapter corruption check), §7.8
    (retention/archival), §8.3 (transaction-safety table). Mirrored in
    `overview.md` §4/§8, ADR-0005, and the roadmap gate note.
  - **Consistency with delivered code:** the corrected `CHECK` was already
    committed and pushed in `d8d617c` (`crates/game-server/migrations/
    0001_init.sql` line 18, plus four real-PostgreSQL tests in
    `crates/game-server/tests/schema.rs`). This round reconciles the documents
    to that delivered constraint; **no migration is rewritten, no second
    migration is added, and no history is reset, amended, or force-pushed.**
  - **Preserved:** the §5.1 state machine and transitions, the §4.3 command
    surface, the §4 protocol, the §5.3 result taxonomy, §7.8 owner decision #3
    (no automatic archival or deletion), and every Round 55–63 outbox/barrier
    correction. **No `Finished → Archived` transition is implemented**; no code,
    dependency, protobuf, schema, or CI change beyond the already-committed
    migration correction. **P3-M3.2 remains unauthorized and is not claimed
    complete.** Round history: review-notes.md round 65 (§60).
