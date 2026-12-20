# ADR-0005 — Persistence: PostgreSQL Authoritative; File Adapter Dev/Test Only; No Redis

- **Status:** **Approved** (rev. 5: transactional-outbox notification intent —
  §13; owner-approved 2026-12-19 — documentation only, no implementation
  authorized; the roadmap P3-M3 entry remains the implementation gate.
  **Round 56 corrections recorded within rev. 5 on 2026-12-19** — completion
  barrier, claim-token read-back fencing, delivered watermark, per-connection
  delivery contract, and "outbox is not an event log"; no revision bump.
  **Round 57 corrections recorded within rev. 5 on 2026-12-19** — channel
  drain interface (`take_one`/`resolve_all`) and watermark-only eligibility;
  no revision bump.
  **Round 58 corrections recorded within rev. 5 on 2026-12-19** — retry
  ordering (one outstanding outbox message per channel), disconnect vs
  writer-termination classification, and writer wake-up semantics; no revision
  bump.
  **Round 59 corrections recorded within rev. 5 on 2026-12-19** —
  reclaim-overlap failure semantics: writer drain continuation after `Failed`
  (R59-2), queued-vs-in-flight bound wording (R59-1), and per-`(row,
  connection)` outcome aggregation at the barrier (R59-3); no revision bump.
  **Round 60 corrections recorded within rev. 5 on 2026-12-19** — the R59-3
  aggregation rule gains a concrete shared mechanism (R60-1, a process-local
  `PairCompletionRegistry` owned by the game's outbox dispatcher; a durable
  variant was evaluated and rejected), and the R59-1 "bounded number of
  same-row duplicates" claim is corrected to **no finite maximum** with
  bound-independent correctness (R60-2); no revision bump, no owner decision
  changed.
  **Round 61 corrections recorded within rev. 5 on 2026-12-19** — two races in
  the Round 60 `PairCompletionRegistry` contract are corrected: the barrier
  **wake-up protocol** (R61-1 — `notify_waiters()` wakes only already-registered
  waiters and stores no permit otherwise, so a notify issued between a barrier's
  aggregate read and its wait is lost; the barrier must **enable its waiter
  before it reads** and re-read after every wake-up) and **entry retirement**
  (R61-2 — `record` is **merge-if-present, drop-if-absent**, registration is the
  sole creator of entries, so a late report over a retired key creates no
  orphan; each key is created at most once and removed at most once, which
   proves the registry is bounded by live pairs); no revision bump, no owner
   decision changed.
   **Round 62 corrections recorded within rev. 5 on 2026-12-19** — the R61-1
   barrier wake-up protocol is corrected **within** the contract (no owner
   decision changed): the `tokio::sync::Notify`/`Notified` semantics are
   verified against **Tokio 1.54.2** (`Cargo.lock`); registration for
   `notify_waiters()` happens at **creation** (not at `enable()`/poll);
   `Notified::disable()` **does not exist** (drop unregisters); `Notified` is
   `!Unpin` and **fused**; and the protocol is renamed **create-before-read**
   (R62-1/R62-2), with corrected R61-3 test wording and a new
   **implementation-level** test list (R62-3). The R61-1 race conclusion and the
   R61-2 retirement rule are **preserved**; no revision bump, no owner decision
   changed)
   **Round 63 corrections recorded within rev. 5 on 2026-12-19** — the
   completion barrier's **wait condition** is corrected: it is
   **"any aggregate is non-terminal (`Pending` or `Failed`)"** (`N ≠ ∅`), not
   "the aggregate is `Pending`". A `Failed` aggregate is non-terminal
   (R56-1), so a barrier that stopped awaiting on it would abandon the row
   before an **overlapping retry** could merge `Written` into the same entry.
   §13 now defines the four-state barrier machine (satisfied / waiting on
   `Pending` / waiting on `Failed` / wait bound exceeded) and states the mark
   predicate as a **single** condition (`N = ∅`) instead of "every terminal
   **and** none `Failed`". Registration over an existing `Failed` entry is a
   **no-op** — never reset to `Pending` (distinct from the `record` path,
   R61-2). The outcome lattice, R59-3 aggregation, R60-1 ownership, R60-2,
   R61-1/R61-2 and the R62 create-before-read protocol are **unchanged**; only
   the predicate that decides when the barrier stops waiting is corrected.
   No revision bump, no owner decision changed, no new IC.
   **Round 65 amendment recorded within rev. 5 on 2026-12-20** — one new
   owner decision, **OD-12** (`multiplayer.md` §14C): the lifecycle/result
   invariant becomes `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT
   NULL`. `Finished` requires a result; the non-terminal states require
   `result IS NULL`; **archival is a post-finish transition that retains the
   original result** and never creates, clears, or changes one; the `result`
   enum is unchanged. Applied in the §8 enforcement-model restatement and the
   §8 retention section. Recorded **within rev. 5 with no revision bump**,
   following the Round 56–63 precedent. **OD-1, AM-1…AM-4, D-1…D-12 and §14
   decisions #1–#7 are preserved verbatim.** Documentation and constraint
   reconciliation only; **no `Finished → Archived` transition is implemented
   and no implementation is authorized.**
- **Date:** 2026-12-08 (rev. 2: 2026-12-13; rev. 3: 2026-12-15; rev. 4:
  2026-12-16; rev. 5: 2026-12-19; Round 56 corrections within rev. 5:
  2026-12-19; Round 57 corrections within rev. 5: 2026-12-19; Round 58
  corrections within rev. 5: 2026-12-19; Round 59 corrections within rev. 5:
  2026-12-19; Round 60 corrections within rev. 5: 2026-12-19; Round 61
  corrections within rev. 5:   2026-12-19; Round 62 corrections within rev. 5:
  2026-12-19; Round 63 corrections within rev. 5: 2026-12-19; **Round 65
  amendment (OD-12) within rev. 5: 2026-12-20**)
- **Supersedes:** rev. 1 (2026-12-08) — file-first MVP with `events.jsonl`
  append log, `record.json`, `UserRepository`/`SessionRepository`/
  `MatchmakerRepository`, and a Redis ephemeral role.
- **Authoritative contract:** `docs/architecture/multiplayer.md` rev. 11 §7
  (persistence), §8 (transactions/idempotency), §13 (exclusions). Where this
  ADR and `multiplayer.md` disagree, `multiplayer.md` wins. Rev. 3 folds the
  Stage 2.7–2.9 schema elements (`create_requests`, token columns, §8.8
  envelope) into the normative text and resolves the design-review blockers
  B1–B6 recorded in the P3-M3 design review (review-notes round 41). The
  elements that correspond to §14A decisions **D-6, D-7, D-8, D-9, D-10**
  were marked *proposed* at rev. 3 design time; they were **owner-approved
  on 2026-12-15** together with this ADR (review-notes round 45), and the
  *proposed* markers in the text below are historical. Approval of this ADR
  does not authorize implementation — the milestone gate is the roadmap
  P3-M3 entry, which still requires separate owner authorization.
- **Rev. 4 amendments (owner-approved 2026-12-16 — documentation only):** two
  contract corrections emerged from the independent P3-M3.1 review (the
  round-48 read-only review; recorded in review-notes round 49). **§11**
  revises the `CreateGame` request/result boundary: the **repository generates
  the new `GameId` and the invitation token** (the caller supplies neither),
  and `create_game` returns a recoverable `CreatedGame { record,
  invitation_token }` so a same-key/same-payload retry replays the **original**
  game identity **and the original token value** — including after a restart —
  while the §5/§8.8 cryptographic contract (hash-only verification, AES-256-
  GCM envelope, AAD, key lifecycle, fail-closed) is **preserved verbatim**.
  **§12** makes the pending draw offer **durable authoritative state**: it is
  persisted in the `games` row, survives a restart, is reconstructed
  identically by `load_game`/`load_active_games`, and is part of the
  authoritative snapshot — with the existing offer/version semantics unchanged
  and **no new restart transition**. Neither amendment authorizes
  implementation; the roadmap P3-M3 gate still applies, and the delivered
   P3-M3.1 artifact is **not accepted** pending the conformance corrections
   (roadmap **P3-M3.1b**). The rev. 3 text below is preserved; the rev. 4
   amendments are additive and marked as such.
- **Rev. 5 amendments (owner-approved 2026-12-19 — documentation only):**
  **OD-1** selects **Option A — the transactional outbox**. The game
  transition and its notification intent are committed **atomically in one
  PostgreSQL transaction** as `notification_outbox` rows (§13; `multiplayer.md`
  rev. 11 §7.3 DDL, §7.3d, §14A **D-12**). This replaces the "in-transaction
  marker" wording of the notification intent in §1 below and in
  `multiplayer.md` §7.2. Four further owner-approved amendments ride with it
  (`multiplayer.md` §14B): **AM-1** preserves strict terminal-event-before-
  authoritative-snapshot ordering (the terminal transition inserts **two**
  outbox rows in one transaction, claimed head-only by version); **AM-2**
  amends the client snapshot rule so a snapshot with a version **lower** than
  the client's applied game version is **rejected**, not applied — an approved
  amendment, not a pre-existing rule; **AM-3** withdraws the special
  version-zero broadcast delivery proposal (`create_game` writes one
  `version = 0`, `kind = 'event'` outbox row atomically, and the creator's
  invitation token reaches the creator only through the private
  `CommandAck::GameCreated`); **AM-4** approves **per-physical-connection**
  registration, snapshot capture, and watermarks. The notification intent is
  therefore **not** a separate post-commit publish step, and durable intent
   still does **not** guarantee client receipt (§13.6). The rev. 3 and rev. 4
   text below is preserved; the rev. 5 amendments are additive and marked as
   such. **Implementation is still not authorized** — the roadmap P3-M3.2 gate
   applies, and the finalized implementation plan lives in
   `docs/architecture/plans/p3-m3.2-postgres-outbox.md`.
- **Round 56 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Five corrections to the
  Round 55 **contract detail**, recorded in place in **§13** and mirrored in
  `multiplayer.md` rev. 11 §6.4/§6.5/§7.3d/§7.4/§14A D-12 and
  `plans/p3-m3.2-postgres-outbox.md`:
  - **R56-1** — the completion barrier is corrected from "≥1 terminal
    completion" to "**every** eligible connection terminal (`Written`/
    `Disconnected`) and **none `Failed`**", or an empty eligible set. `Failed`
    is non-terminal and **blocks** the mark.
  - **R56-2** — the claim `UPDATE` returns `claim_token`, validated by
    **read-back before any registry mutation or enqueue**; the enqueue is
    fenced by that validation plus the process-local lock, **not** by the
    mark. The Round 55 implication that a failed mark prevents a stale
    enqueue is withdrawn.
  - **R56-3** — the per-connection watermark `W_c` is the **delivered**
    watermark, so a connection `Written` for a terminal version's event row
    stays eligible for that version's **snapshot** row.
  - **R56-4** — a **per-connection delivery contract** is normative: FIFO,
    one message at a time, exactly-once handle resolution, failure halts that
    connection's queue, close resolves pending handles `Disconnected`.
  - **R56-5** — the outbox is **not an event log**: it stores delivery and
    recovery payloads, is keyed by delivery state, holds at most one event and
    one snapshot row per version, and has **no replay-from-outbox recovery
    path**. The §1 "in-transaction marker" wording is already replaced by
    §13; no other text changes.
  OD-1 and AM-1…AM-4 are **unchanged**; the Round 55 revision history and the
  rev. 3/rev. 4 text below are preserved as history. **Implementation is still
  not authorized** — the roadmap P3-M3.2 gate applies.
- **Round 57 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Two corrections to the Round 56
  **contract detail**, recorded in place in **§13** and mirrored in
  `multiplayer.md` rev. 11 §6.4/§7.4 and `plans/p3-m3.2-postgres-outbox.md`:
  - **R57-1** — the channel drain interface and writer contract are made exact:
    the Round 56 `take_all` wording is replaced by a three-operation interface —
    `push` (append under `L_game`), `take_one` (the writer takes exactly one
    message, no lock held), and `resolve_all(completion)` (resolve every queued
    handle exactly once) — and the nine-item per-connection writer contract is
    made explicit (obtain-one, in-flight isolation, success ⇒ `Written` and
    continue, failure ⇒ resolve `Failed` and **halt that connection's drain**,
    successors queued and unresolved, retry lands ahead of successors, disconnect
    resolves in-flight + queued exactly once `Disconnected`, cancellation/
    termination resolves in-flight + queued exactly once). This supersedes the
    loose "halts until the earlier message resolves" wording.
  - **R57-2** — eligibility is the **delivered watermark alone**: the Round 56
    "exclude a connection with a recorded terminal completion for the row being
    dispatched" rule is **withdrawn**; eligibility is `E = { c : c registered
    AND W_c < V }` **alone**, so a connection `Written` for a terminal version's
    event row remains in the retry set for **both** the event row (a duplicate
    deduplicated per AM-2) and the snapshot row. Duplicate-tolerant retry is the
    sole recovery path; the ordering invariant is enforced by head-only claim,
    the corrected barrier, and the writer halt — **not** by exclusion.
  OD-1 and AM-1…AM-4 are **unchanged** (AM-2's application strengthened —
  duplicate-tolerant retry is the sole recovery path). The Round 55/56 revision
  history and the rev. 3/rev. 4 text below are preserved as history.
  **Implementation is still not authorized** — the roadmap P3-M3.2 gate applies.
- **Round 58 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Three corrections to the Round
  56/57 **contract detail**, recorded in place in **§13** and mirrored in
  `multiplayer.md` rev. 11 §6.4/§7.4 and `plans/p3-m3.2-postgres-outbox.md`:
  - **R58-1** — retry ordering: the Round 56/57 "retry lands **ahead of** any
    successors" claim is **retracted**. The normative rule is **at most one
    outstanding outbox message per (connection, game) channel** — the AM-4
    initial snapshot is the channel's first frame and always precedes any outbox
    message. The invariant is enforced by head-only claim, the completion
    barrier, and one message per (row, connection) per dispatch attempt; a retry
    is the **sole** entry on a halted channel (the queue is provably empty at
    retry time). The only transient two-message window is the concurrent-worker
    reclaim overlap, fenced by the claim-token read-back and the mark fencing,
    FIFO-safe and deduplicated per AM-2.
  - **R58-2** — disconnection vs writer termination: a dropped `oneshot::Sender`
    alone does **not** prove disconnection. `Disconnected` is a terminal success
    only when the connection lifecycle establishes an actual physical disconnect
    (queued handles resolved `Disconnected` under `L_game`; the in-flight handle
    resolved `Disconnected` by the writer observing the close). An unexpected
    writer cancellation while the connection stays registered drops the in-flight
    `Sender` **without** a lifecycle disconnect, so that drop is classified
    **`Failed`** (non-terminal, blocks the mark) until the lifecycle restarts the
    writer (queued messages retained) or removes the connection under `L_game`
    with `resolve_all(Disconnected)`.
  - **R58-3** — writer wake-up semantics: the channel carries a private internal
    `Notify` (not a fourth public operation). `push` enqueues under the channel
    mutex then `notify_one()`; the writer checks the close flag, drains via
    `take_one`, and waits on the notify when the queue is empty; the close path
    sets the flag under the mutex then notifies. Enqueue-before-notify makes the
    race free; the writer drains until empty before waiting, so a single stored
    permit suffices.
  OD-1 and AM-1…AM-4 are **unchanged** (AM-1's application restated exactly —
  the ordering invariant now rests on the one-outstanding-message invariant;
  AM-4's application clarified — the initial snapshot is the first frame). The
  Round 55/56/57 revision history and the rev. 3/rev. 4 text below are preserved
  as history. **Implementation is still not authorized** — the roadmap P3-M3.2
  gate applies.
- **Round 59 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** One correction to the Round
  56/57/58 **contract detail** — the concurrent-worker reclaim overlap leaves
  the writer's failure transition incomplete: worker A's in-flight message can
  fail while reclaiming worker B's same-row duplicate is already queued, yet
  the Round 58 rule halts the writer unconditionally and says it resumes only
  when a retry installs a new message. Recorded in place in **§13** and
  mirrored in `multiplayer.md` rev. 11 §6.4/§7.4, the roadmap P3-M3.2 gate,
  and `plans/p3-m3.2-postgres-outbox.md`:
  - **R59-1** — invariant wording made exact: "at most one outstanding outbox
    message" now distinguishes **queued** messages from the writer's
    **in-flight** message. Normal-operation bound: each `(physical connection,
    game subscription)` channel holds at most one outstanding message.
    Concurrent-reclaim bound: the same channel may additionally hold a bounded
    number of **same-row** duplicates. The bound is **per channel** — not per
    row and not per game. The AM-4 init snapshot remains the channel's first
    frame. The Round 58 "queue is provably empty at retry time" claim is
    corrected: the queue may already hold a same-row reclaim duplicate.
  - **R59-2** — writer drain continuation after `Failed` (**replaces** the
    Round 58 unconditional halt): after resolving `Failed`, the writer takes
    the next message once via `take_one()` and compares its **outbox row
    identity** (`game_id`, `version`, `kind` — fields already carried on
    `OutboxMessage`; the failed message's identity is a writer-local variable;
    no interface change, no fourth public operation). **Queue empty** ⇒
    effective halt: the writer blocks on the wake-up notify, the connection
    stays registered, the next attempt is lease-driven. **Same row identity** ⇒
    a permitted same-row reclaim duplicate ⇒ write and continue draining.
    **Different row identity** ⇒ a legitimate successor of an already-dispatched
    row ⇒ write and continue draining (reachable only when the failed row's
    pair aggregate reached `Written` via another attempt, since `Failed` is
    non-terminal and blocks the barrier, and `Disconnected` removes the channel
    entirely). An **impermissible successor** (a different row while the failed
    row is undispatched) **cannot occur** under head-only claim — the
    comparison is a **defensive assertion**; if ever observed, the writer pushes
    it back via `push()` (append, never reorder) and halts. **No busy loop:**
    each `take_one()` removes one message, and the failed message is never
    retried by the writer (its next attempt is lease-driven).
  - **R59-3** — per-`(row, connection)` outcome aggregation at the barrier:
    under the reclaim overlap a single `(row, connection)` may receive several
    completion attempts; the barrier aggregates them deterministically — **any
    attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒ `Disconnected`;
    else `Failed`; else `Pending`**. A stale worker's `Failed` never overrides
    a peer's `Written`; a stale worker's mark attempt returns 0 rows (token
    fencing); the writer records each resolution under the message's row
    identity so the barrier reads the aggregate, and deduplication remains per
    AM-2.
  OD-1 and AM-1…AM-4 are **unchanged** — AM-1's application *clarified* (the
  drain continuation preserves strict terminal-event-before-snapshot ordering
  under the reclaim overlap) and AM-2's application unchanged (duplicate-tolerant
  retry remains the sole recovery path). The Round 55/56/57/58 revision history
  and the rev. 3/rev. 4 text below are preserved as history, clearly labelled.
  **Implementation is still not authorized** — the roadmap P3-M3.2 gate
  applies.

## Context

Durable data in the initial release: **games only** — game record, seats,
ordered move history, and command records (idempotency). The workspace
manifests do **not** declare a SQL driver today: dependency selection (SQLx
with its PostgreSQL feature, async-trait, an AES-256-GCM crate, test
container/CI PostgreSQL provisioning) is an **implementation choice** to be
made in the authorized P3-M3 milestones under the AGENTS.md dependency-
evaluation rule (evaluate existing dependencies first; verify version
compatibility against Cargo.lock) — **not** an owner decision. The project
brief requires provider switching to never silently destroy or overwrite data.

Phase 2 consolidation (transcript §Phase 2; `multiplayer.md` rev. 9;
consolidation landed at rev. 3) supersedes the rev. 1 model:

- The **append-only operation-envelope log** (`events.jsonl`, `game_events`
  table, CRC framing, class-A/B/C recovery) is replaced by **relational
  rows + transactions**: `games`, `game_players`, `game_moves`,
  `game_commands`, plus the Stage 2.7 `create_requests` record
  (`multiplayer.md` §6.5, §7.3, §8.8).
- **PostgreSQL is authoritative**; the file adapter is demoted to
  **dev/test only** and single-process.
- **Redis is excluded entirely** (§13) — no ephemeral role, no scaling role
  in the initial release.
- **Users/sessions/matchmaking persistence is deferred**: the initial release
  authenticates behind the `SessionVerifier` abstraction with an in-memory
  dev implementation (ADR-0009); matchmaking and ratings are excluded
  (§13). `UserRepository`, `SessionRepository`, and `MatchmakerRepository`
  are therefore **not** part of the initial schema.

## Decision

### 1. Repository abstraction in `game-server` (approved — D-9)

```text
trait GameRepository: Send + Sync {
  async fn create_game(...) -> Result<CreatedGame, RepoError>
      // the §8.8 CreateGame transaction, as one atomic unit
      // (games + game_players + create_requests; token hash + envelope);
      // rev. 4 (§11): the repository generates game_id + token and returns
      // CreatedGame { record: GameRecord, invitation_token }
  async fn load_game(game_id) -> Result<Option<GameRecord>, RepoError>
  async fn load_active_games(...) -> Result<Vec<GameRecord>, RepoError>
      // restart recovery: every game with non-terminal state (§7.7)
  async fn commit_transition(transition: Transition) -> Result<CommitResult, RepoError>
      // the §8.2 transaction IN FULL, as one atomic unit
}
```

**Transaction ownership (normative intent — D-9, approved 2026-12-15).** The
repository owns the **complete** state-dependent transaction. All
state-dependent checks — membership/authorization, lifecycle preconditions,
legality, expected-version — execute **inside** the adapter's transaction
against the locked, up-to-date row (§8.2 steps 4–9), never against a
  pre-lock stale copy held by the caller. `commit_transition` persists, in one
  atomic unit: the transition (lifecycle change, move rows, version bump),
  the `game_commands` command record (including the stored ack payload and
  `resulting_version` — §3 below), and the notification intent — **rev. 5
  (§13): as `notification_outbox` rows inserted inside the same transaction**
  (one event row; plus one snapshot row when the transition is terminal, per
  `multiplayer.md` rev. 11 §14A **D-12** / **AM-1**). `create_game`
owns the §8.8 creation transaction **and generates the new `GameId` and the
invitation token itself** (rev. 4 — §11: the caller supplies neither; the
repository returns the recoverable `CreatedGame`). There is **no separate
`record_command_result`** method: a command result outside its transition
transaction would break the atomicity the idempotency contract depends on.
`list_open_games` is **deferred to P4** (lobby) together with `GameSummary`
(§14A D-3); it is not part of P3-M3.

`Transition` bundles the candidate transition data (lifecycle change, move
row(s), version bump, command identity + payload hash, notification intent —
**rev. 5 (§13):** the intent is carried as outbox row data, not as a caller-
supplied post-commit publish)
so the whole thing commits (or rolls back) together. `CommitResult` carries
the committed `version` and the reconstructed accepted ack. `RepoError`
variants map to the §10 taxonomy: persistence failures ⇒ `INTERNAL_ERROR`
(subcode `persistence`); `DUPLICATE_COMMAND`/`STALE_VERSION`/`conflicting
_payload` surface through the sequence's own rejection paths (§8.2/§8.4), not
as opaque repository errors.

Async trait (`async-trait` or AFIT — implementation choice); domain/session
code depends only on the trait. Domain models (`chess-models`) are kept
separate from any DB row types inside the adapters; `GameRecord` is a
`chess-models` type per §14A D-3 (approved 2026-12-15). Both adapters implement the
same trait; session logic never learns which adapter is active. With
durable persistence the in-memory `GameRegistry` becomes a **post-commit
projection/cache** rebuilt from the repository at startup (§7.7 restart
recovery) — it is no longer the authoritative store.

### 2. Schema v1 (PostgreSQL; mirrored by the file adapter document)

**Six tables** (rev. 5) — `games`, `game_players`, `game_moves`,
`game_commands`, `create_requests`, and **`notification_outbox`** (§13) —
with the exact DDL, constraints, and invariant-enforcement table in
`multiplayer.md` §7.3–§7.4 (rev. 11), which is authoritative. Summary of the
rev. 9 changes folded in here (each corresponds to a §14A decision
owner-approved on 2026-12-15 — round 45):

| Change | Decision |
|---|---|
| `game_commands.payload_hash` is `BYTEA NOT NULL CHECK (octet_length = 32)` (raw digest at rest; file adapter stores lowercase hex), matching `invitation_token_hash`'s representation; `create_requests.payload_hash` likewise | D-10 (approved) |
| `game_commands` drops `outcome` and `error_code`; every recorded row is an **accepted/processed** command (P3-M2 parity: `RecordedCommand` records accepted commands only; ordinary rejections are re-validated, never permanently replayable) | D-7 (approved) |
| `game_commands.resulting_version` becomes `BIGINT NOT NULL CHECK (>= 0)` — accepted no-op commands (e.g. a processed-but-not-granted draw claim) record the **unchanged** current version, so the ack's `version` always equals `resulting_version` | D-6/D-7 (approved) |
| `game_commands.ack_payload TEXT NOT NULL` — a **versioned JSON envelope** (`{"v":1, …}`) serialized from the full accepted `CommandAck`; the §8.2 replay path reconstructs the stored ack from it; strict decoding, unknown version ⇒ fail closed | D-6 (approved) |

**Rev. 4 addition (§12):** the `games` table additionally carries two nullable
columns — `pending_draw_offer_player_id UUID NULL` and
`pending_draw_offer_created_at_version BIGINT NULL` — with
`CHECK ((pending_draw_offer_player_id IS NULL) =
(pending_draw_offer_created_at_version IS NULL))`, and the offerer must be a
 seated player (enforced by a composite FK to `game_players(game_id,
 player_id)`, or an equivalent transaction-level invariant — §12). The exact
 DDL is normative in `multiplayer.md` §7.3 (rev. 11).

**Rev. 5 addition (§13):** a sixth table — `notification_outbox` — carries the
notification intent, inserted **inside the owning transaction** (never as a
post-commit side effect). Its DDL, `CHECK (kind IN ('event','snapshot'))`,
`UNIQUE (game_id, version, kind)`, `CHECK (version <> 0 OR kind = 'event')`,
and the partial head index
`idx_outbox_head ON notification_outbox (game_id, version) WHERE
dispatched_at IS NULL` are normative in `multiplayer.md` §7.3 (rev. 11), with
the delivery protocol in §7.3d.

Enforcement model (unchanged from `multiplayer.md` §7.4, restated):
`lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL` `CHECK`
(**OD-12**, `multiplayer.md` §14C, owner-approved 2026-12-20 — archival is a
post-finish transition that **retains** the result recorded at `Finished`);
unique seats; `UNIQUE (game_id, ply)`;
compare-and-swap version update (defensive safeguard);
`UNIQUE (game_id, player_id, command_id)` and `UNIQUE (player_id, command_id)`
as DB constraints with the §8.4 `23505` rollback-and-retry recovery; history
↔ version consistency (move row + command row share `resulting_version`,
inserted atomically); **rev. 4 (§12):** the pending-draw-offer pair is
set/cleared atomically with the version bump and the offerer is always a
seated player; **rev. 5 (§13):** the notification intent is committed in the
same transaction as the transition it describes, at most one `event` row and
at most one `snapshot` row exist per `(game_id, version)`, a terminal
transition's event row is claimed and delivered **before** its snapshot row
(head-only claim ordering, `multiplayer.md` rev. 11 §7.3d — AM-1), and no
outbox payload contains a plaintext invitation token.

**Normative security invariant (D-6):** `game_commands.ack_payload` is
written **only** for commands of an existing game. `CommandAck::GameCreated`
is **never** stored there — a creation ack contains the plaintext
invitation token, and creation acks are reconstructed on replay per §8.8
from `create_requests` + `games.invitation_token_encrypted` (decrypted,
never persisted in plaintext). P3-M3 acceptance includes a test asserting no
stored ack payload contains a token. **Rev. 4 (§11):** the reconstruction is
**repository-owned** — `create_game` recovers the original token from the
envelope and returns it in `CreatedGame { record, invitation_token }`; the
caller no longer needs to hold the original request to answer a replay. The
invariant is unchanged: the plaintext token is never stored, and the
recovered value exists only in transient memory.

- **Driver/tooling (implementation choice):** schema migrations are checked
  in under `crates/game-server/migrations/` (provider-agnostic layout); the
  concrete SQL driver (SQLx and its PostgreSQL feature is the leading
  candidate, not a pinned or "verified" choice), its feature set, and
  `SQLX_OFFLINE` + committed `.sqlx/` data vs runtime queries are decided at
  P3-M3.2 under the AGENTS.md dependency-evaluation rule. No separate
  migration tool in MVP.
- Transactions for every mutating command follow the normative sequence in
  `multiplayer.md` §8.2 (idempotency lookup → row lock → post-lock
  idempotency re-lookup → membership → lifecycle → legality →
  expected-version check → candidate transition → atomic persist → commit →
  publish).
- **Isolation and failure recovery** (`multiplayer.md` §8.4, normative):
  transactions run at **READ COMMITTED** — the step-5 re-lookup relies on
  per-statement snapshots to see a command committed while the transaction
  waited for the row lock; other isolation levels are not claimed to
  behave identically. Deadlocks (`40P01`) / serialization failures
  (`40001`) are retried in a fresh transaction preserving the original
  `command_id` and payload; an unhandled `23505` aborts the transaction,
  which is rolled back and re-run with the idempotency lookup. No ack or
  publish before commit (§8.5).
- **No distributed locks** (`multiplayer.md` §8.6): the PostgreSQL
  adapter's concurrency is controlled by transactions + version CAS +
  unique constraints; the in-memory milestone (P3-M2) uses a process-local
  per-game keyed mutex instead (§8.7) — neither uses distributed locks.

### 3. Durable ack representation (approved — D-6)

The idempotency contract (§4.4) requires a same-payload retry to return the
**stored result** — the original accepted ack — before *and* after a restart.
For commands of an existing game the stored result is the `game_commands`
row itself:

- `ack_payload` holds a **versioned JSON envelope** (`{"v": 1, …}`)
  serialized from the full accepted `CommandAck` variant
  (`MoveAccepted` with `command_id`/`version`/`uci`/`san`/`fen`;
  `DrawClaimResult` with `command_id`/`version`/`granted`/`reason`;
  `CommandAccepted` with `command_id`/`version`). Deterministic field order
  is not required (the payload is parsed, not compared byte-wise), but the
  envelope **must** carry the version discriminator and be strictly
  deserialized.
- **Validation on replay:** unknown `v` ⇒ fail closed (`INTERNAL_ERROR`,
  `persistence`); the parsed ack's `version` must equal the row's
  `resulting_version` (defensive load-time check — mismatch ⇒ fail closed);
  deserialization failure ⇒ fail closed, never a fallback to re-derivation.
- **Accepted no-ops** (a draw claim that is processed but not granted —
  `granted: false`, no state transition, no version bump) are recorded as
  accepted commands with `resulting_version` equal to the **unchanged**
  current version, so `ack.version == resulting_version` holds for every
  row.
- **Alternatives evaluated (not adopted):** (a) storing only the
  distinguishing fields (`granted`/`reason`) and re-deriving the rest —
  rejected: the derivation rules (FEN reconstruction, granted inference) are
  fragile and duplicate the ack construction logic; (b) storing the
  serialized Protobuf ack — rejected for `GameCreated` by the token invariant
  above and for stability reasons already recorded in §8.8 alternative 4;
  (c) not persisting acks and re-running the command — rejected: a replay
  must return the *original* result, not a newly computed one.

### 4. Rejected-command policy (approved — D-7)

**Rev. 3 removes `outcome` and `error_code` from `game_commands`.** The
recorded-command store keeps P3-M2 parity (`registry/state.rs`
`RecordedCommand`: "Only accepted commands are recorded; rejections are
not"):

- Every `game_commands` row is an **accepted/processed** command. A retried
  **ordinary rejection** (stale version, illegal move, wrong lifecycle,
  seat conflict) is **re-validated against current state** on retry — it is
  **not** persisted and therefore **not permanently replayable** as a
  rejection. This matches the P3-M2 behavior exactly and the §8.2 sequence
  (rejections return `Error`, never a stored ack).
- An **accepted no-op** (processed draw claim, not granted) *is* persisted —
  it produced an ack (`DrawClaimResult { granted: false }`) under the §4.4
  contract, so the idempotency store must replay it (D-6).
- **If** the owner ever wants a `rejected` outcome persisted (replayable
  rejections), that is a **different semantic** — a rejection becomes an
  immutable recorded result with its own lifecycle — and must **stop for
  explicit owner approval** before any schema or code change. Rev. 3 does
  **not** propose it; the `outcome`/`error_code` columns are removed, not
  repurposed.

### 5. Invitation-token contract (preserved verbatim — no change)

> **Rev. 4 note (§11):** the cryptographic contract below — generation
> randomness, hashing, envelope layout, AAD, key lifecycle, plaintext
> handling — is **unchanged**. Rev. 4 amends only the *boundary*: a
> `CreateGame` caller never supplies a token, the **repository generates it**,
> and the token-bearing `CreateGame` result is a transient `CreatedGame`
> (§11). The security boundary is not weakened.

The P3-M2/M3 token contract (§9.6, §8.8 envelope, §14A D-5 — approved
2026-12-15) is **unchanged** by this ADR and by D-6…D-10. Restated so the
persistence design is auditable against it:

- **Token:** 32 CSPRNG bytes (256-bit recommendation; ≥128-bit floor);
  wire representation URL-safe base64 **without padding**.
- **Verification:** SHA-256 over the **raw 32 decoded bytes** under the
  fixed domain-separation prefix `"chess.invitation-token.v1"`; constant-
  time fixed-size digest comparison; the raw token is never stored, logged,
  or echoed.
- **Envelope (PG):** `games.invitation_token_encrypted` is the §8.8
  61-byte AES-256-GCM envelope (key-version ‖ 96-bit CSPRNG nonce ‖
  ciphertext ‖ 128-bit tag), AAD-bound to
  `game_id ‖ 0x1F ‖ creator_player_id ‖ 0x1F ‖ command_id ‖ 0x1F ‖
  key_version`, creator identity reconstructed from the matched
  `create_requests` row with fail-closed checks.
- **Key:** externally provisioned (env/secret store), never derived, never
  in the database or logs, stable across restarts, never silently replaced;
  missing/invalid key with durable recovery enabled ⇒ **fail closed**;
  rotation deferred (envelope carries the key-version byte precisely so
  rotation needs no schema change).
- **Plaintext:** never persisted anywhere by either adapter; the ciphertext
  is retained while the semantic-replay guarantee holds (§7.3/§7.8
  retention).

**How each adapter satisfies it:**

| Aspect | PostgreSQL adapter | File adapter (dev/test) |
|---|---|---|
| Hash | `games.invitation_token_hash BYTEA NOT NULL CHECK (octet_length(invitation_token_hash) = 32)` (§7.3 DDL) | raw 32-byte digest in the game document (JSON base64/hex of the **digest only**) |
| Envelope | `games.invitation_token_encrypted BYTEA` (§7.3 DDL declares `BYTEA NULL`; the 61-byte §8.8 envelope length is enforced by the envelope layout/decryption checks, not a column `CHECK`) | the same §8.8 envelope bytes (base64 in the game document) — identical layout, AAD, and checks |
| Key | same externally provisioned data key | same externally provisioned data key; same fail-closed rules |
| Recovery path | §8.8 steps 2–3 (decrypt via `create_requests` match) | §7.7 index → game document → decrypt via the index's `command_id`/`player_id` match |

The file adapter **reuses the same AES-256-GCM envelope**; it never stores
the plaintext token, and its dev/test status does not relax the contract.

### 6. Payload-hash representation (approved — D-10)

`game_commands.payload_hash` and `create_requests.payload_hash` are
**`BYTEA NOT NULL CHECK (octet_length = 32)`** holding the raw 32-byte
canonical SHA-256 digest, consistent with `invitation_token_hash`:

- The **canonicalization is unchanged**: the digest is produced by the
  existing `conv::payload_hash` (domain-separated SHA-256 over the canonical
  command payload). Rev. 3 changes the *storage representation* only — from
  unpinned `TEXT` to raw `BYTEA` — never the algorithm or the input
  normalization.
- **File adapter:** the digest is stored as **lowercase hex** (exactly 64
  hex characters for 32 bytes) in JSON documents; equality semantics are
  exact byte equality of the decoded 32-byte digests.
- **Comparison:** payload-hash comparison is an equality check for duplicate
  detection — **not** a security comparison, so constant-time comparison is
  not required (unlike the token-digest check, §5).

### 7. File adapter (dev/test only) — CreateGame idempotency (approved — D-8)

- **Layout:** one JSON document per game at `<data>/games/<game_id>.json`
  containing the game record, players, ordered moves, command records
  (including `ack_payload` envelopes), and the token hash + encrypted
  envelope; **plus** a CreateGame idempotency index at
  `<data>/create_requests/<player_id>/<command_id>.json` mirroring the
  `create_requests` row — `{ player_id, command_id, payload_hash (lowercase
  hex of the 32-byte digest), game_id, created_at }`; plus
  `<data>/_meta/format` (layout version + provider id). Both UUID path
  components must be in canonical lowercase-hyphenated form; a loader that
  encounters a non-conforming component **rejects** the entry (quarantine
  rules below), never interprets it. The rev. 1 `events.jsonl` /
  `record.json` split is superseded by whole-document replacement.
- **Creation sequence (mirrors §8.8 without multi-file atomicity
  assumptions):** under a process-local per-`(player_id, command_id)`
  mutex: (1) index lookup — found with same `payload_hash` ⇒ replay path
  (§8.8 semantic replay via the game document's envelope), found with
  different `payload_hash` ⇒ `DUPLICATE_COMMAND`; (2) generate `game_id` +
  token, compute digest/envelope in memory; (3) atomically write the game
  document; (4) atomically write the index entry; (5) ack **only after both
  writes** are durable. The index is written **after** the game document, so
  a committed index entry always references a present game document.
- **Crash safety without atomic multi-file writes:** a crash between (3) and
  (4) leaves an **orphan game document** — a game whose `game_id` appears in
  no index entry. It is unreachable by any client (no ack was delivered, no
  `game_id` was shared), so it cannot corrupt idempotency or replay. Restart
  recovery **quarantines** orphan game documents (byte-for-byte preserved,
  structured report, never repaired — the §7.7 corruption policy). Index
  entries are **never deleted** (indefinite retention, §7.6/§7.8).
- **Atomic replacement** — POSIX procedure:
  1. write the temp file;
  2. `fsync` the temp file — **content durability**;
  3. `rename` temp → target — **atomic visibility**: readers see the old or
     the new file, never a partial;
  4. `fsync` the **parent directory** — **directory-entry durability**: the
     rename is itself a directory mutation and only survives power loss once
     the directory has been fsync'd.

  The three guarantees are deliberately distinct. *Visibility* is atomic on
  POSIX **and** Windows (`MoveFileExW(..., REPLACE_EXISTING)`); *content
  durability* is `fsync`/`FlushFileBuffers` on both; *rename durability* is
  the explicit step-4 directory fsync on POSIX, while on Windows the
  directory entry is flushed by NTFS's own metadata/journal handling — there
  is no separate directory-fsync call, so Windows rename durability is
  **delegated to the filesystem's journaling and is not claimed to equal the
  POSIX procedure**. No cross-platform guarantee is overstated here.
- **Read-modify-write serialization:** every mutating command's **entire**
  read-modify-write operation is serialized under the process-local
  per-game keyed mutex of `multiplayer.md` §8.6/§8.7 (the file adapter's
  counterpart of the PostgreSQL row lock). The critical section covers, in
  order: loading the current game document; idempotency lookup; membership
  and lifecycle validation; expected-version validation; candidate-
  transition computation; the atomic replacement above; and updating
  visible in-memory state and publishing only after the replacement
  succeeds. The atomic rename guarantees **file visibility**, not command
  serialization — serialization comes solely from the mutex. Single-process
  only: **no PostgreSQL transaction semantics and no cross-process
  guarantee** (single-process limitation below).
- **Corruption handling:** on load, validate the format-version header,
  strict-parse the JSON, and check structural invariants (seat uniqueness,
  ply uniqueness/contiguity, version consistency, `result` non-`NULL` exactly
  when the lifecycle is `Finished` or `Archived` — **OD-12**, `multiplayer.md`
  §14C).
  **Load fails; the file is preserved byte-for-byte; the game is
  quarantined** (no session created); a structured report (game id, path,
  failing check, expected-vs-actual) is logged. Recovery code **never**
  truncates, rewrites, renames-away, or silently repairs; resuming requires
  explicit operator action.
- **Single-process limitation:** no cross-process locking; two server
  processes sharing a data directory have undefined behavior. Documented,
  not mitigated. **Config validation rejects the file adapter when the
  production flag is set.**
- **Restart recovery:** on boot, load games with non-terminal state and
  reconstruct each deterministically — `ChessGame::reconstruct_from_fen(
  initial_fen)` then apply each UCI in `ply` order (chess-core); the rebuilt
  aggregate must equal the state the snapshot reports at `current_version`
  (`multiplayer.md` §7.5). Create-replay recovery works across restart via
  the index: `create_requests` entry → game document → envelope → decrypt
  with the reconstructed AAD (§8.8 checks); missing/invalid key ⇒ fail
  closed (§5).

### 8. Retention

- `game_commands` records are **retained alongside the game**. Finished games
  are **retained indefinitely**; there is **no silent auto-deletion**.
- **Pruning is deferred.** If introduced, it must not remove records within
  the supported retry window: a client may retry an unacknowledged command
  indefinitely, so a command record may only be pruned after it is
  acknowledged **and** the game is archived — and archival is deferred, so in
  the initial release **all command records are retained**
  (`multiplayer.md` §7.6).
- Archival (`Finished → Archived`) exists in the lifecycle but is **not
  automated** in the initial release (owner-approved decision #3,
  2026-12-14 — `multiplayer.md` §7.8/§14: retain finished games
  indefinitely; **no automatic archival or deletion**; manual archival may
  be considered later only if operational evidence justifies it). Archival
  **retains** the result recorded at `Finished` — it never creates, clears, or
  changes a result (**OD-12**, `multiplayer.md` §14C, owner-approved
  2026-12-20), so a retained row stays consistent with the §7.4 `CHECK` and
  with the pruning rule above. **No `Finished → Archived` transition is
  implemented.**
- File-adapter `create_requests` index entries are never deleted (same
  indefinite-retention rule); orphan game documents are quarantined, not
  deleted (§7).

### 9. Provider switching safety (the no-data-loss rule)

- Selection is config (`STORAGE_PROVIDER`); both adapters implement the same
  trait; config validation rejects the file adapter under the production flag.
- Providers **refuse to initialize** over an unrecognized/incompatible layout
  (fail-fast with a clear error; never `create_dir_all` + overwrite).
- Switching is an **explicit operator migration**: documented
  `export file → postgres` commands, versioned formats, dry-run + checksum
  report. No implicit migration, ever.

### 10. PostgreSQL integration testing (P3-M3 acceptance requirement)

The PostgreSQL adapter is accepted only against a **real PostgreSQL** —
never mocks (mocks prove application logic, not PG locking/transaction
semantics; §12.1). Required coverage:

- concurrent same-key `CreateGame` (exactly one committed game);
- same-key / different-payload `CreateGame` ⇒ `DUPLICATE_COMMAND`;
- concurrent commands on the same game (stale ⇒ `STALE_VERSION`; concurrent
  identical retries ⇒ post-lock replay, §8.2 step 5);
- rollback behavior (any mid-transaction failure ⇒ no rows visible, no ack);
- `23505` recovery (rollback + fresh transaction with idempotency lookup);
- `40P01`/`40001` bounded retry (original `command_id`/payload preserved);
- atomic persistence of game state + move rows + command result + CreateGame
  recovery data in one unit;
- restart/reconnect recovery (repository reload + §7.5 reconstruction);
- token recovery after restart, and fail-closed behavior when the key is
  unavailable;
- **rev. 4 (§11):** same-key/same-payload `CreateGame` retry returns the
  **original** `game_id` **and the original invitation-token value**,
  including after a restart (semantic replay via the envelope);
- **rev. 4 (§11):** missing/invalid recovery-key configuration with durable
  recovery enabled ⇒ fail closed — never a substitute key, never a newly
  generated retry token, never a silent non-recoverable fallback;
- **rev. 4 (§12):** a pending draw offer survives a restart and is
  reconstructed identically by `load_game` and `load_active_games`;
- **rev. 4 (§12):** the offerer of a pending draw offer is always a seated
  player (composite FK or transaction-level invariant + test).
- **rev. 5 (§13):** a transition that fails mid-transaction leaves **no**
  `notification_outbox` rows visible (atomicity of intent with state);
- **rev. 5 (§13):** the terminal transition inserts its `event` row **before**
  its `snapshot` row and the head-only claim order delivers the event first
  (AM-1), verified against a real PostgreSQL row lock — not a simulated
  in-memory approximation;
- **rev. 5 (§13):** claim/lease-boundary tests — a reclaim whose token is
  re-read under a concurrent writer, and a `mark dispatched` issued at the
  exact expiry boundary (equality ⇒ mark fails, reclaim succeeds);
- **rev. 5 (§13):** a `create_game` transaction inserts exactly one
  `version = 0`, `kind = 'event'` row, and no outbox payload anywhere contains
  a plaintext invitation token.

The CI mechanism (a PostgreSQL service container or Testcontainers) is an
**implementation choice** the P3-M3 milestone must specify; §12.1's
documentation rule applies (test reports state what was validated against
real PG vs the fallback).

### 11. CreateGame generation and recoverable creation result (rev. 4 — owner-approved 2026-12-16)

Rev. 4 amends the `CreateGame` **request/result boundary** so the component
with durable storage — the repository — owns identity and token generation,
and so a same-key/same-payload retry can recover the **original** creation
result **after a restart**. The §5 cryptographic contract (token-generation
randomness, SHA-256 digest, AES-256-GCM envelope, AAD binding, key lifecycle,
fail-closed rules, plaintext handling) is **preserved verbatim**; only *who
generates* and *how the result is returned* change. This closes the round-48
finding that a caller-supplied token cannot be recovered once the caller has
crashed before acking.

**Generation ownership (normative).** `create_game` generates the new
`GameId` and a fresh invitation token **inside** the creation transaction.
`CreateGameRequest` carries **no** caller-supplied token, token hash, or game
id — only the authenticated principal (`actor`), the idempotency key
(`command_id`), and the creator's chosen color. The repository owns the
**whole** §8.8 creation transaction as one atomic unit: the `create_requests`
idempotency lookup, `GameId` + token generation, the §9.6 digest and §8.8
encrypted-envelope computation, the atomic insert of the game row + creator
seat + idempotency record, and — on a replay hit — recovery of the
**original** result. The caller (registry) never issues the token and never
needs to hold the original request to answer a replay.

**Recoverable creation result (normative).** `create_game` returns
`CreatedGame`, not a bare `GameRecord`:

```text
struct CreatedGame {
    record: GameRecord,               // chess-models GameRecord (no token field)
    invitation_token: InvitationToken, // chess-models redacting newtype
}
```

- Both field types are `chess-models` types (`GameRecord`,
  `InvitationToken`). `CreatedGame` is owned by the **game-server repository
  boundary**; it is **not** a `chess-models` type and derives **no**
  `Serialize`/`Deserialize` — it carries the plaintext token and must never be
  serializable.
- The repository public API must **not** depend on `registry::CommandAck`. The
  **registry** maps `CreatedGame` → `CommandAck::GameCreated` (the ack carries
  `command_id`, creation `version = 0`, `game_id`, and the plaintext token).
- `GameRecord` is **unchanged**: it still carries only `invitation_token_hash`
  and `invitation_token_encrypted`, never the plaintext. The plaintext token
  exists **only** in transient application memory (the `CreatedGame` result and
  the reconstructed `GameCreated` ack) and is never persisted, logged, echoed,
  or included in any snapshot or event (§5 plaintext rule).

**Semantic replay returns the original token (normative).** A same
`(actor, command_id)` retry with the same canonical payload returns the
**original** `game_id` **and the original invitation-token value** — before
*and* after a restart. Recovery path: the matched `create_requests` row →
`games.invitation_token_encrypted` → decrypt with the reconstructed AAD
(§8.8/§5) → the original plaintext token, returned in `CreatedGame`. A
different payload under the same key ⇒ `DUPLICATE_COMMAND`
(`conflicting_payload`). The token is **never** re-generated on replay, and a
newly generated token is **never** substituted for the original.

**Fail-closed recovery (normative).** When durable recovery is enabled and the
data key is missing or invalid, `create_game` (and the replay path) **fails
closed** with a persistence error: it never substitutes a different key, never
generates a new retry token, and never silently falls back to a non-recoverable
result. This matches the §5 key-lifecycle rule and the §7 file-adapter
recovery path.

**Durable vs in-memory adapters.** The restart-recovery guarantee above
applies to the **durable** adapters (PostgreSQL authoritative; file adapter).
The test-only in-memory fake is **not** durable across process restarts and
its non-durability is unchanged — it documents the limitation rather than
simulating recovery.

**Relationship to the transient-ack precedent (D-5 tension resolved).** The
§14A D-5 "hash-only" boundary governs **stored** values. The plaintext token
in `CreatedGame`/`GameCreated` is a **transient in-memory** value, exactly as
the P3-M2 registry's transient accepted-command ack cache already holds it
(`registry/mod.rs`) — transient memory, not storage. The security boundary
(plaintext never persisted) is therefore **not** weakened.

### 12. Pending draw-offer persistence (rev. 4 — owner-approved 2026-12-16)

Rev. 4 makes the **pending draw offer durable authoritative state** (the
round-48 "Option A"). The offer is part of the game's authoritative state: it
**survives a restart**, is **reconstructed identically** by `load_game` and
`load_active_games`, and is **part of the authoritative snapshot** (§6.2).
The existing offer/version semantics are **unchanged** — offer creation,
cancellation, acceptance, declination, and every lifecycle transition that
clears the offer keep their current version semantics, and **no new restart
transition or version** is introduced.

**Schema (normative; exact DDL in `multiplayer.md` §7.3 rev. 11).** The
`games` table gains two nullable columns:

```sql
pending_draw_offer_player_id          UUID   NULL,
pending_draw_offer_created_at_version BIGINT NULL,
CHECK ((pending_draw_offer_player_id IS NULL)
       = (pending_draw_offer_created_at_version IS NULL))
```

The two columns are **always set or always null together** (the `CHECK`).
When set, the offerer **must be a seated player** of the game.

**Offerer-is-seated enforcement (normative).** The existing `game_players`
table already declares `UNIQUE (game_id, player_id)` (§7.3/§7.4), so the
constraint is cleanly expressible as a **composite foreign key** on `games`:

```sql
FOREIGN KEY (id, pending_draw_offer_player_id)
    REFERENCES game_players (game_id, player_id)
```

With PostgreSQL's default `MATCH SIMPLE` semantics the FK is **not enforced
while `pending_draw_offer_player_id IS NULL`** (a game is created with no
offer), so the circular reference with `game_players.game_id → games.id` is
**benign**: the `games` row inserts first (FK column null), the seat rows
follow, and a later offer `UPDATE` finds the seated player already present.
Games are never deleted (§7.6/§7.8 indefinite retention), so no `ON DELETE`
action is needed. **Either way** — composite FK or an equivalent
transaction-level invariant — P3-M3 acceptance must include a test that the
offerer of a pending offer is always a seated player. (The file adapter has no
real FK and must enforce the invariant in its transactional write path.)

**Read model (normative).** `GameRecord` (chess-models, D-3 placement
unchanged) gains:

```rust
pending_draw_offer: Option<PendingDrawOffer>,
```

`PendingDrawOffer { offerer_player_id, created_at_version }` is the existing
chess-models type (`chess-models::game`). `created_at_version` is the game
version **immediately before** the offer-creation transition incremented it —
matching the current in-memory behavior. The repository populates this field
in `load_game`/`load_active_games` from the two columns (both null ⇒ `None`;
both set ⇒ `Some`).

**Transactional clearing (normative).** The offer state is persisted
**atomically with the game version bump and the accepted-command record** in
the same transaction as the transition that sets or clears it. It is cleared
**in the same transaction** as: offer cancellation, declination, acceptance,
a move that clears the outstanding offer, resignation/termination, and **any
other existing lifecycle/draw-offer transition that clears the offer** (§5.5).
No transition that clears the offer may leave a stale offer row.

**File adapter (normative).** The file adapter's game document must represent
the same pending-offer state (both fields, or neither), enforce the
offerer-is-seated invariant in its write path, and reconstruct it identically
on restart recovery (§7).

**Acceptance (normative).** P3-M3 acceptance adds: a pending draw offer
**survives a restart** and is reconstructed identically by `load_game` and
`load_active_games`; the offerer is always a seated player (composite FK or
transaction-level test); and offer set/clear is atomic with the version bump
and command record.

### 13. Transactional outbox notification intent (rev. 5 — owner-approved 2026-12-19)

**Decision (OD-1, Option A).** The notification intent becomes a durable
**outbox row committed inside the transition's own transaction**. There is no
post-commit "publish" step that can be lost: the intent and the state it
describes are durable together or not at all.

**Schema (normative; exact DDL in `multiplayer.md` §7.3 rev. 11).**

```sql
CREATE TABLE notification_outbox (
    id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    game_id       UUID   NOT NULL REFERENCES games(id),
    version       BIGINT NOT NULL CHECK (version >= 0),
    kind          TEXT   NOT NULL CHECK (kind IN ('event','snapshot')),
    payload       TEXT   NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    attempts      INT    NOT NULL DEFAULT 0,
    dispatched_at TIMESTAMPTZ NULL,
    claimed_at    TIMESTAMPTZ NULL,
    claim_owner   TEXT   NULL,
    claim_token   UUID   NOT NULL DEFAULT gen_random_uuid(),
    claim_expires_at TIMESTAMPTZ NULL,
    UNIQUE (game_id, version, kind),
    CHECK (version <> 0 OR kind = 'event')
);
CREATE INDEX idx_outbox_head ON notification_outbox (game_id, version)
    WHERE dispatched_at IS NULL;
```

**Ordering key (normative).** Workers claim **head-only** rows for a game,
ordered by `version ASC, (kind = 'snapshot')::int ASC, id ASC`
(`event` = 0, `snapshot` = 1). The identical ordering key is used by the claim,
by head determination, and by tests. `FOR UPDATE` without `SKIP LOCKED`; the
claim is a **two-statement** transaction (a CTE that locks the row before the
outer projection, so the sampled PostgreSQL clock is taken **after** the row
lock under READ COMMITTED, with an EPQ re-read), and `mark dispatched` is a
separate statement gated on the claim token.

**Insertion points (normative).**

- A **non-terminal** transition inserts one `(version, 'event', …)` row.
- A **terminal** transition inserts **two** rows in the same transaction —
  `(V, 'event', MoveApplied)` and `(V, 'snapshot', snapshot)` — preserving
  **AM-1** strict event-before-snapshot ordering.
- `create_game` inserts one `(0, 'event', GameCreatedEvent)` row atomically
  (**AM-3**): the version-zero broadcast is an ordinary row, not a special
  delivery mechanism, and it **never** contains the invitation token — the
  creator receives the token only through the private `CommandAck::GameCreated`
  (`chess.proto` `GameCreatedEvent` carries `{ creator_player_id, color }`).

**Payload.** A versioned JSON envelope (`{"v": 1, …}`) serialized from the
`ServerMessage` payload, following the §3 `ack_payload` convention. No payload
carries a plaintext invitation token; the version-zero and `MoveApplied`
payloads are confidential-safe (the token is absent by construction).

**Claim, lease, and fencing (normative).** A worker claims a head row,
recording `claim_owner`, `claim_token`, `claim_at`, and `claim_expires_at`
sampled from PostgreSQL server time **after** the row lock. The claim `UPDATE`
returns the freshly written `claim_token` (`RETURNING id, claim_token,
claim_expires_at`); the worker holds that token for the whole dispatch. A
reclaimed row is re-claimed by a **different** token; the previous holder's
`mark dispatched` carries its own token and therefore **fails** if it was
superseded.

**Round 56 correction — what the mark does and does not prove.** The
Round 55 text implied that a failed mark retroactively prevented a stale
worker's registry write and enqueue. It does not: the registry write and the
enqueue **precede** the mark. The correct protocol is:

1. acquire the process-local per-game lock;
2. claim the row (two-statement transaction; `RETURNING id, claim_token,
   claim_expires_at`); zero rows ⇒ release the lock and back off, touching
   neither the registry nor the mark;
3. **validate the claim token by read-back** — a plain non-locking
   `SELECT claim_token, claim_expires_at FROM notification_outbox WHERE id =
   $1` — accepting only if the token equals the step-2 token,
   `dispatched_at IS NULL`, and `claim_expires_at > clock_timestamp()`. This
   happens **before any registry mutation or enqueue**;
 4. update the in-memory claim registry, register a `Pending` pair-completion
    entry for **every** `c ∈ E` in the `PairCompletionRegistry` (R60-1, rule 1
    — a monotone merge, a no-op over an existing entry), and enqueue to each
    eligible connection **in the same lock critical section** as step 3's
    validation. Lock order `L_game` → registry mutex → channel mutex, with the
    registry mutex released **before** any `push`;
 5. release the lock;
  6. await per-connection completions with **no lock held**, reading the pair
     aggregate for every captured `c ∈ E` from the `PairCompletionRegistry`
     (R60-1, rule 4 — an absent entry is terminal) and waiting on the registry's
     `changed` notify while **any aggregate is non-terminal (`Pending` or
     `Failed`, R63 — the wait condition is `N ≠ ∅`, §7.2 of the plan)**, using
     the **create-before-read** protocol (R61-1, corrected by R62-1/R62-2):
     create a `Notified` waiter **before** the read (creation registers it for
     `notify_waiters()`; `enable()` is optional), `await` only while **some
     aggregate is still non-terminal**, use a **fresh** future each iteration,
     and **re-read after every wake-up** — the notify is an **edge hint**, the
     aggregate the **authoritative state**; `notify_waiters()` is **required**
     and `notify_one()` is **rejected** (one stored permit cannot serve N barrier
     waiters). No lock is held across the create, the read, or the `await`. A
     `Failed` aggregate therefore does **not** end the wait (R63-1): the barrier
     stays in state 3 and waits, bounded by IC-9, for an overlapping attempt's
     `record` to merge `Written`/`Disconnected` into the same entry. On IC-9
     expiry the worker aborts **without marking** and the row stays undispatched
     and reclaimable.
 7. `mark dispatched`, fenced on the token, followed by cleanup rule 6(a) —
    remove that row's registry entries for all connections under `L_game` and
    notify.

Consequently the **enqueue is authorized by the step-3 token validation plus
the lock serialization, not by the mark**. A remote reclaim landing between
step 3 and step 4 leaves the step-7 mark failing: the stale worker records no
completion and the row is retried, and the earlier enqueue is an idempotent
duplicate under **AM-2**. Per-connection ordering is unaffected, because a
connection's delivery channel is owned and written by exactly one process.

The in-memory claim registry is only ever written under the process-local
per-game lock, and every write is token-checked: a paused worker that resumes
after a reclaim cannot overwrite newer registry state, because its token no
longer matches. **Guarantees split:** mutual exclusion and fencing are
enforced by **PostgreSQL**; the single-instance process-local lock (R13) is
what makes the in-memory registry a safe cache and additionally serializes
registry mutation, recipient recomputation, enqueue, registration, and
disconnect **within one process only**. It is **not** claimed to provide
multi-instance safety, and no cross-process ordering claim is made for the
enqueue itself. Crash windows are therefore: intent committed but unclaimed
(undispatched, reclaimable after lease expiry) and enqueued but unmarked
(re-claimed, re-enqueued, duplicate delivery tolerated).

**Completion boundary (normative; M3.2 ↔ P3-M4; predicate collapsed by R63-2).**
A row is `dispatched` only when **every** eligible physical connection has
reported a **terminal** completion — `Written` or `Disconnected` — **and none has
reported a retryable `Failed` completion**, and never merely because an
in-memory connection queue accepted the message. Under the lattice
`Pending < Failed < Disconnected < Written` the two clauses are **the same**
condition: `Failed` is non-terminal, so "every `c ∈ E` terminal" is exactly
"`N = ∅`" and already excludes `Failed`. The Round 56 phrasing is retained above
as historical text; **R63-2** reduces it to one predicate.

The eligible set is **recomputed under the per-game lock at dispatch** as
`E = { c : c registered AND W_c < V }`, and is a **fixed set captured at that
critical section**: a connection registering later cannot extend an in-flight
row's recipient set. `W_c` is that connection's **delivered watermark** — the
highest version `v` such that `c` has a terminal completion for **every**
outbox row of version ≤ `v`. For a terminal version with two rows, `W_c`
advances past `V` only after **both** the event row and the snapshot row are
terminally completed for `c`. This is required: with `W_c` defined by *applied*
version, a connection already `Written` for a terminal version's **event** row
would satisfy `W_c = V` and be excluded from the **same version's snapshot**
row — it would apply the terminal event but never receive the authoritative
snapshot carrying `result`. **Eligibility is determined by the delivered
watermark alone (R57-2 correction):** there is **no separate exclusion** for a
connection with a recorded terminal completion for the row being dispatched. A
connection `Written` for a terminal version's event row still has `W_c =
V - 1 < V`, so it remains in the retry set for **both** the event row (a
duplicate it deduplicates per AM-2) and the snapshot row. The per-connection
ordering invariant is enforced by head-only claim, the corrected barrier, and
the writer halt — not by exclusion.

**`Failed` is non-terminal and retryable while the connection remains
registered**, and it **blocks the mark**. There is no partial-success mark:
the row stays undispatched, is reclaimable after lease expiry, and is retried
with a recomputed recipient set. Recovery is **retry**, not gap detection: a
device whose connection has no later message cannot detect a gap, so the
Round 55 statement that "`Failed`-only with no written peers is recoverable by
client gap detection" is **withdrawn**. The liveness trade-off is explicit: a
persistently `Failed` connection blocks that game's whole outbox head (head-only
claim ⇒ later versions wait), which is bounded by P3-M4's send timeout and
half-open detection closing the connection, and is observable via `attempts`
and `claim_expires_at` (IC-10). **M3.2's test doubles must therefore support a
"stuck" mode.** Duplicates on retry are deduped client-side per **AM-2**
(event `V <= last_applied_version` ⇒ discard; snapshot `V >=
last_applied_version` ⇒ re-apply idempotently; `V < last_applied_version` ⇒
discard stale). **At most one outstanding outbox message per `(physical
connection, game subscription)` channel** (R58-1, wording corrected by R59-1,
bound corrected by R60-2): the bound distinguishes **queued** messages from the
writer's **in-flight** message. Normal operation: each channel holds at most one
outstanding message. Concurrent-worker reclaim overlap: the same channel may
additionally hold **same-row** duplicates, and the number is **not bounded by
any finite maximum** — it equals the number of dispatch attempts made while
prior attempts are outstanding, **unbounded in the worst case** (repeated lease
expiry with a stuck writer). The scope is **per channel** — not per row and not
per game. **Correctness is bound-independent:** duplicates are FIFO-appended
(`push`, append — never reordered), each is resolved **exactly once**, and they
merge into the pair aggregate by a monotone, order-independent rule, so the
aggregate, the barrier outcome, and AM-1 ordering do not depend on the count,
and exactly **one** registry entry exists per `(row, connection)` regardless of
attempt count. Bounding is **operational only**: lease length and worker count
(IC-6), the barrier wait bound (IC-9), `attempts` alerting (IC-10), and — in
P3-M4 — `send_timeout` and half-open detection closing a stuck connection.
The AM-4 initial snapshot is the channel's first
frame and always precedes any outbox message, and the single-outstanding bound
is enforced by head-only claim, the completion barrier (per the pair aggregate,
R59-3, read from the registry, R60-1), and
one message per (row, connection) per dispatch attempt. A retry never
overtakes a queued same-row message: it installs a fresh message and fresh
handle via `push` (append), and the queue is **not necessarily empty** at
retry time — a same-row reclaim duplicate from another worker may already be
queued (the Round 58 "provably empty at retry time" claim is corrected; the
Round 56/57 "before any successor" wording is **retracted**). The only
transient multi-message window is the concurrent-worker reclaim overlap,
fenced by the claim-token read-back and the mark fencing, FIFO-safe and
deduplicated per AM-2.

**Per-connection delivery contract (normative; R57-1 corrected, R58-2/R58-3
clarified, R59-2/R59-3 corrected).** Each connection's queue is strictly FIFO
and drained **one message at a time** (`take_one`); every completion handle is
resolved **exactly once**. Success resolves `Written` and the drain continues.
A failure resolves `Failed`, after which the writer applies the **row-identity
drain-continuation rule** (R59-2; replaces the Round 58 unconditional halt):
the writer takes the next message once via `take_one()` and compares its
**outbox row identity** (`game_id`, `version`, `kind` — fields already carried
on `OutboxMessage`; the failed message's identity is a writer-local variable;
no interface change, no fourth public operation). **Queue empty** ⇒ effective
halt: the writer blocks on the wake-up notify, the connection stays registered,
and the next attempt is lease-driven. **Same row identity** ⇒ a permitted
same-row reclaim duplicate ⇒ write and continue draining. **Different row
identity** ⇒ a legitimate successor of an already-dispatched row ⇒ write and
continue draining (reachable only when the failed row's pair aggregate reached
`Written` via another attempt, since `Failed` is non-terminal and blocks the
barrier). An **impermissible successor** (a different row while the failed row
is undispatched) cannot occur under head-only claim — a **defensive
assertion**; if ever observed, the writer pushes it back via `push()` (append,
never reorder) and halts. **No busy loop:** each `take_one()` removes one
message, and the failed message is never retried by the writer.

**Per-`(row, connection)` outcome aggregation (R59-3, normative).** Under the
reclaim overlap a single `(row, connection)` may receive several completion
attempts (worker A's in-flight message and worker B's queued duplicate). The
barrier aggregates them deterministically: **any attempt `Written` ⇒
`Written`; else any `Disconnected` ⇒ `Disconnected`; else `Failed`; else
`Pending`**. `Written` dominates `Disconnected`; `Disconnected` dominates
`Failed`. A stale worker's `Failed` never overrides a peer's `Written` (the
pair aggregate is terminal, so `W_c` can advance and the mark can proceed once
every other connection is terminal); a stale worker's mark attempt returns 0
rows (token fencing), so the pair aggregate is recorded by the surviving
worker. The writer records each resolution's outcome under the message's row
identity so the barrier reads the aggregate rather than a single attempt.

**Shared mechanism for the aggregation (R60-1, normative; completes R59-3).**
The rule above states *what* the barrier must read but not *how* independent
completion receivers — worker A's writer, worker B's writer, the disconnect
lifecycle — share per-`(row, connection)` outcomes. The independent
`oneshot::Sender<Completion>` handles alone provide no shared history, so the
mechanism is a **process-local shared registry owned by the game's outbox
dispatcher** (M3.2 scope; R13 single-instance):

```rust
enum PairOutcome { Pending, Failed, Disconnected, Written }

struct PairCompletionRegistry {
    inner: Mutex<HashMap<(GameId, Version, Kind, ConnectionId), PairOutcome>>,
    changed: Notify,
}
```

The key is the outbox row's `UNIQUE (game_id, version, kind)` triple **plus**
the physical connection identity. **No new `OutboxMessage` field, no schema
change, and no fourth public channel operation** are added.

1. **Registration.** The dispatching worker registers a `Pending` entry for
   **every** `c ∈ E` inside the claim step's `L_game` critical section,
   **before** any `push`. The write is a **monotone merge that is a no-op if
   the key already exists**, so a retry never erases a prior outcome:
   registering over an existing `Failed` leaves the barrier waiting on that
   `Failed` until the new attempt resolves; registering over an existing
   terminal outcome preserves it.
2. **Reporting.** Every resolving party — the writer on success (`Written`) or
   failure (`Failed`), the drain-continuation path, the `resolve_all` path
   (`Disconnected`), and the R58-2 drop classification (`Failed` for a
   cancellation-while-registered drop, recorded by the party that observes the
   drop — the connection lifecycle, which owns the writer task's join handle) —
   calls `record(key, outcome)` under the registry mutex **immediately after**
   resolving the handle, then issues `changed.notify_waiters()`.
   **`record` is merge-if-present, drop-if-absent (R61-2):** if the key exists
   the rule-3 merge applies; if the key is **absent** the outcome is **dropped** —
   no entry is created and **no notify** is issued, because the retirement that
   made the key absent already notified.
3. **Merge.** `record` applies the lattice **`Pending < Failed < Disconnected
    < Written`** and keeps the **max**, monotonically. Recording is therefore
    **order-independent (commutative)**, a stale `Failed` never lowers a peer's
    `Written`, and the aggregate the barrier reads equals the R59-3 rule exactly.
 4. **Barrier read (R61-1 corrected; R62-1/R62-2; wait predicate corrected by
     R63).** The barrier performs a short mutex read of the aggregate for every
     captured `c ∈ E`, holds **no other lock**, and — while **any aggregate is
     non-terminal (`Pending` or `Failed`, i.e. `N ≠ ∅`)** — waits on `changed`
     with no lock held (bounded by IC-9) using the **create-before-read**
     protocol: create a `Notified` waiter **before** the read (creation registers
     it for `notify_waiters()`; `enable()` is optional), `await` it only while
     **some aggregate is still non-terminal**, use a **fresh** future each
     iteration, and **re-read after every wake-up**. It marks **only** when
     `N = ∅`; a `Failed` aggregate leaves it waiting in state 3 for an
     overlapping attempt's merge (R63-1). An **absent entry is terminal**:
     unregistered ⇒ `Disconnected` (R58-2); registered ⇒ a peer already marked
     the row, so cleanup (a) ran. The combination "absent + registered + row
     undispatched" **never arises** (an invariant asserted in tests, not handled
     as barrier behaviour). The Round 60 sentence "every mutation — record
     **and** cleanup — notifies, so no terminal transition is missed" is
     **corrected**: notifying after every mutation is **necessary but not
     sufficient**, because `notify_waiters()` wakes only already-registered
     waiters and stores **no permit** otherwise, and a `Notified` created after
     a notify never observes it. The barrier must therefore **create its
     `Notified` before it reads**; the aggregate is the authoritative state and
     the notify is only an edge hint. `notify_one()` alone is **rejected** — one
     stored permit cannot serve N barrier waiters.
5. **Attempt association.** The key is **attempt-agnostic** by design: all
   attempts for a `(row, connection)` merge into one entry. Per-attempt
   attribution stays in the durable `attempts` field (IC-10) and the claim-token
   history. **No fencing is added on the record path** — the durable fence
   remains the claim token at the mark, which returns 0 rows for a superseded
   worker.
6. **Cleanup.** (a) The worker that **marks** a row removes that row's entries
    for **all** connections under `L_game`, then notifies. (b) The disconnect
    critical section removes **all** entries of the disconnecting connection for
    that game under `L_game`, then notifies — a reconnect is a new physical
    identity per **AM-4**, so old keys are never reused. (c) Lease expiry changes
    nothing: the row is undispatched and its entries persist for the next
    attempt. (d) Cancellation records `Failed`, and the entry persists until the
    row is resolved or cleaned up. (e) A process restart leaves the registry
    **empty**: rows are undispatched and reclaimable, and a retry re-registers
    `Pending` — **no durable state is required**. A record racing a cleanup finds
    the key **absent** and is **dropped** (R61-2): **no entry is re-created**, so
    no orphan accumulates for a marked row or an unregistered connection. The
    Round 60 claim that such a record "may re-insert a terminal entry … removed
    by cleanup (a) when its row is marked — bounded" is **corrected**: for a
    **marked** row cleanup (a) has already run and never runs again (a row is
    marked exactly once), so a re-inserted entry would be a **permanent** orphan.
    **Registration is the sole creator of entries**; each key is **created at most
    once and removed at most once** per process lifetime, which **proves** the
    registry is bounded by the number of **live** `(row, connection)` pairs.
    **No tombstones, no new field, no new lock, no lock-order change.**
7. **Lock order.** `L_game` → registry mutex → channel mutex. The registry
   mutex is released **before** `push` on the registration path and is a **leaf**
   on the record path. The order is acyclic, and **no lock is held across any
   await or notify** — which is what lets the barrier observe another worker's
   outcome without blocking the writers.

**Round 61 corrections (2026-12-19 — documentation only, *within* rev. 5;
no revision bump; no owner decision changed).** Two races inside the Round 60
mechanism are corrected. Both are contract details of the existing registry;
OD-1 and AM-1…AM-4 are preserved verbatim.

- **R61-1 — barrier wake-up protocol (corrected by R62-1/R62-2, verified
  against Tokio 1.54.2).** The Round 60 rule 4 claim that "every mutation —
  record **and** cleanup — notifies, so no terminal transition is missed" is
  **necessary but not sufficient**. Exact `tokio::sync::Notify` semantics,
  **verified against Tokio 1.54.2** (the version pinned in `Cargo.lock`; the
  IC-5 verification step for this protocol is discharged):
  `notify_waiters()` wakes **only waiters already registered** at the call
  instant and performs **no wake-up and stores no permit** when none are
  registered; `notify_one()` wakes at most one waiter and otherwise stores
  **exactly one** permit (surplus calls while a permit is stored are no-ops);
  **`Notify::notified()` registers the returned `Notified` for `notify_waiters()`
  delivery at creation** — the future captures the `notify_waiters_calls` counter
  and is guaranteed to receive a `notify_waiters()` wake-up as soon as it has been
  created, even before it is polled or enabled (the R61 claim "not registered
  until polled or `enable()`d" is **wrong** for `notify_waiters()`);
  `Notified::enable(Pin<&mut Self>) -> bool` is **optional** and registers only
  for `notify_one()`, has **no effect** on `notify_waiters()` delivery, and
  requires `Pin<&mut Self>` because `Notified` is **`!Unpin`**; **`Notified` is
  fused** (a completed future returns `Ready` on every later poll, so a loop must
  use a **fresh** future each iteration); and **there is no `Notified::disable()`
  in 1.54.2** — unregistration happens on **drop**. Consequently a `record` or a
  cleanup issued **between** a barrier's aggregate read and the **creation** of
  its `Notified` is **lost** (the future captures the already-incremented counter
  and never observes it), and the barrier blocks until IC-9 expires. **Corrected
  protocol — create before read, re-read after every wake (R62-2):**

  ```rust
  loop {
      // (1) CREATE before the read: the future captures notify_waiters_calls now,
      //     so every later notify_waiters() is observed at the next poll.
      let notified = changed.notified();
      tokio::pin!(notified);
      // Optional: notified.as_mut().enable();  // registers for notify_one() only.
      let outcomes = /* short mutex read per c in E, no lock held */;
      // (2) break iff N = empty: every c in E is Written or Disconnected.
      //     Non-terminal means Pending OR Failed (R63-1); the predicate is one
      //     condition, not two (R63-2), because Failed is non-terminal.
      if outcomes.iter().all(|o| matches!(o, Written | Disconnected)) {
          break;                      // (3) drop unregisters (no disable() exists)
      }
      notified.as_mut().await;        // (4) wakes on the next record/cleanup notify
      // (5) fresh future next iteration — a completed Notified is fused.
      // (6) IC-9 bounds BOTH waiting states (Pending and Failed).
  }
  ```

  *(R63-1/R63-2: the loop body and the create-before-read ordering are unchanged
  from R62-2. Only the break predicate is spelled out, and the wait condition it
  guards is `N ≠ ∅` — **not** "the aggregate is `Pending`". See plan §7.2,
  "Barrier state machine (normative, R63)".)*

  Normative rules: **(1)** create the `Notified` before the read, because
  `notify_waiters()` delivery is determined by the counter captured at creation
  (R62-1); `enable()` is **optional** and registers only for `notify_one()`;
  **(2)** a wake-up is an **edge hint** — the barrier re-reads the aggregate after
  every wake and decides only from state, so the **aggregate is authoritative**
  and a spurious wake is harmless; **(3)** `notify_waiters()` is **required** and
  `notify_one()` is **rejected** — several barrier waiters may be created on one
  game's `changed` notify at once (workers A and B both in the barrier under the
  reclaim overlap), and one stored permit cannot serve N waiters; the Round 58
  channel argument (a single stored permit suffices, R58-3) **does not transfer**
  because that notify has exactly one consumer per channel while `changed` has N
  barrier waiters; **(4)** no lock is held across the create, the read, or the
  await (rule 7, unchanged); **(5)** cancellation is safe — dropping the
  `Notified` unregisters the waiter (the `Drop` impl; no `disable()` exists), and
  a notify issued with **no** created waiter is **not lost information**, because
  the barrier re-reads on entry and after every wake; **(6)** every mutating path
  notifies — `record` with the key present, cleanup (a) on mark, cleanup (b) on
  disconnect, and the R58-2 cancellation classification — **except a dropped
  record** (R61-2, key absent: the retirement already notified). Rejected
  alternatives: `notify_waiters()` alone (Round 60, loses the wake-up);
  `notify_one()` alone (multi-waiter failure); a `watch`-based generation counter
  (equivalent but adds a second reactive field, a per-read comparison, and a new
  invariant — **not adopted**); tombstones.

- **R61-2 — entry retirement.** The Round 60 rule 6(e) allowance that a record
  racing a cleanup "may re-insert a terminal entry … removed by cleanup (a) when
  its row is marked — bounded" is **false for a marked row**: a row is marked
  **exactly once** (`dispatched_at` is set and the mark predicate requires
  `dispatched_at IS NULL`), so cleanup (a) never runs again and a re-inserted
  entry would be a **permanent orphan**. **Corrected rules:** `record` is
  **merge-if-present, drop-if-absent** (absent ⇒ dropped, no entry, no notify);
  **registration is the sole creator of entries** (only the claim step's `L_game`
  critical section, before any `push`); absence means the pair was already
  retired by cleanup (a) (row marked) or cleanup (b) (connection unregistered),
  both of which already notified, so dropping loses **no wake-up and no
  information**. There are **no tombstones, no new field, no new lock, and no
  lock-order change** — `record` stays a registry-mutex **leaf** and retirement
  keeps the order `L_game` → registry mutex. Each key is **created at most once
  and removed at most once** per process lifetime (a marked row is never
  re-registered; a different row is a different `version`/`kind` key; a
  reconnect is a **new physical identity** per AM-4, hence a new `ConnectionId`),
  which **proves** the registry is bounded by the number of **live** `(row,
  connection)` pairs — upgrading the Round 60 "bounded" claim from an assertion
  to a consequence of the lifecycle. Rule 4's "absent ⇒ terminal" and the
  invariant "absent + registered + undispatched never arises" remain sound.

**No new IC is introduced.** R61-1 and R61-2 are normative contract details, not
implementation choices; IC-9 still bounds the barrier wait and its existing
condition ("the barrier must not hold `L_game` across the wait") is preserved.

**Durable pair-completion state evaluated and rejected (Option B).** Storing
per-`(row, connection)` outcomes in the database would add a schema change
(against **OD-1**), a transaction-ownership question (the writer resolves
outside any DB transaction), retry/replay logic, cleanup, and write
amplification, with **no correctness gain**: under R13 single-instance the only
consumer of the aggregate is the in-process barrier, and the durable source of
truth is already the outbox row plus the claim token (the mark and its fencing).
The registry replaces nothing durable and changes no owner decision. For the
eventual multi-instance migration (a P4 limitation, R13), a durable or
distributed coordination would replace the registry behind the **same barrier
rule**; the barrier interface does not change.

**Disconnection vs writer termination (R58-2).** A dropped `oneshot::Sender`
alone does **not** prove disconnection. `Disconnected` is a terminal success
**only** when the connection lifecycle establishes an actual physical disconnect:
queued handles are resolved `Disconnected` under `L_game` via `resolve_all`, and
the in-flight handle is resolved `Disconnected` by the writer observing the
close — and that device recovers by reconnecting and receiving a fresh
authoritative snapshot at a version ≥ the interrupted one. An **unexpected
writer cancellation while the connection stays registered** drops the in-flight
`Sender` **without** a lifecycle disconnect, so that drop is classified
**`Failed`** (non-terminal, blocks the mark) — not `Disconnected` — and the row
stays undispatched until the lifecycle (owner of the writer join handle) either
restarts the writer (queued messages retained, drain resumes) or removes the
connection under `L_game` with `resolve_all(Disconnected)`. Each handle is
resolved exactly once.

**Writer wake-up (R58-3).** The channel carries a private internal `Notify` (not
a fourth public operation). `push` enqueues under the channel mutex then
`notify_one()`; the writer checks the close flag, drains via `take_one`, and
waits on the notify when the queue is empty; the close path sets the flag under
the mutex then notifies. Enqueue-before-notify makes the race free; the writer
drains until empty before waiting, so a single stored permit suffices and no
wake-up is lost.

**Ordering (both levels, normative).** *Outbox-row level:* head-only claim
ordering delivers the event row before the snapshot row becomes head.
*Per-connection level:* the snapshot row is not claimed until the event row is
dispatched, and dispatch requires every eligible connection to be terminal, so
no connection can be sent the snapshot before its event is resolved; each
connection's channel is FIFO and owned by one process, with messages enqueued
in claim order. **Invariant: no later snapshot may be written on a connection
while an earlier terminal event for that connection is unresolved.**

**Boundary (normative; M3.2 ↔ P3-M4).** **P3-M3.2** owns durable notification
intent, claim/reclaim with fencing and lease, per-connection channels,
recipient recomputation and completion aggregation — including the
process-local `PairCompletionRegistry` that implements the R59-3 aggregation
(R60-1) — the `NotificationSink`
**trait** plus the `Completion` enum and its test doubles (including the
"stuck" mode), per-connection initialization and watermarks (**AM-4**), and
persistence/concurrency/real-PostgreSQL tests. **P3-M4** owns real socket
writes and completion callbacks, the WebSocket writer task, send timeout,
half-open detection, connection lifecycle, and transport-level ordering
enforcement. An M3.2 `Written` outcome is a **test-double outcome** modelling
socket-write completion: the barrier semantics are fully validated with **no
transport**, and P3-M4 supplies the real sink behind the same trait with the
same `Completion` enum and the same barrier rule — no duplication.

An empty eligible-recipient set marks the row dispatched without
delivery (no loss: the next connection's snapshot initialization carries the
authoritative state). Durable intent does **not** guarantee client receipt,
and retries may duplicate delivery to connections that already succeeded —
client-side deduplication and snapshot recovery restore correctness.

**The outbox is not an event log (clarification, Round 56).** The table is a
durable **notification-delivery coordination** mechanism storing delivery and
recovery payloads. It is not the canonical chess-game history and not an event
sourcing model: the authoritative state and move history remain `games` +
`game_moves` + `initial_fen`; the table is keyed by delivery state
(`dispatched_at`, `claimed_at`, `claim_owner`, `claim_token`,
`claim_expires_at`) rather than by an append-only event sequence; it holds at
most one event row and one snapshot row per version; and **no replay-from-
outbox recovery path exists**. Event payloads are therefore stored in the
outbox as **delivery records**, not as history.

**Per-connection initialization (AM-4, normative).** Each physical connection
registers itself, captures the authoritative snapshot at its own serialization
boundary, establishes its **own** watermark, enqueues its initial snapshot, and
only then activates normal event delivery — so it cannot observe an event that
should follow its snapshot before that snapshot is enqueued. A second device
joining an existing player subscription gets its **own** boundary and does not
reuse the existing device's watermark; already-initialized connections are not
blocked while another device initializes. The subscription lifetime rule is
unchanged: a logical subscription is removed when its **last** physical
connection disconnects; there are no persistent empty-audience subscriptions.

**Snapshot application (AM-2, approved amendment).** A snapshot whose `version`
is **lower** than the client's currently applied game version is **rejected**;
an equal or higher version may be applied under the protocol's normal
validation rules. Snapshot application must not regress game state. This is an
approved amendment to the previous unconditional-replace rule, not a
pre-existing one, and it is consistent with event-version handling and
reconnect recovery.

**Alternatives rejected.** Option B (post-commit publish out of the
transaction) was rejected: a crash between commit and publish loses the
notification while the state change survives, which no retry loop can recover.
Option C (no durable intent; registry-only fan-out) was rejected for the same
reason plus the loss of the ordering key. The version-zero special-delivery
proposal (AM-3) and unconditional snapshot replacement (pre-AM-2) are
withdrawn.

**Open items (implementation choices, not owner decisions).** IC-1…IC-14 in
`docs/architecture/plans/p3-m3.2-postgres-outbox.md` §16 — SQLSTATE/constraint
surface, CI PostgreSQL job, AES-GCM crate, async-trait style, runtime, retry
bound/backoff, migration mechanism, key provisioning, barrier wait bound,
`attempts` alert threshold, `claim_owner` format, partial index adoption,
worker count, and the in-memory vs DB-backed enqueue gate. IC-1 (the
SQLSTATE/constraint-name surface) gates the P3-M4 design.

## Why not other layouts

- **File-first / JSONL event log (rev. 1)**: the append log's recovery
  machinery (CRC framing, envelope classes, seq chains) duplicated what
  relational constraints + transactions give for free, and the file backend
  could not deliver the concurrency guarantees (§8.4) the protocol requires.
  PostgreSQL is authoritative from the start; the file adapter survives only
  as a zero-infrastructure dev/test convenience.
- **Redis (any role)**: excluded in the initial release (`multiplayer.md`
  §13). If ever reintroduced it is a cache/relay only; the durable path
  remains PG. The rev. 1 "RDB/AOF is not a durability strategy" caveat is
  retained as a standing rule but is currently moot.
- **User/session/matchmaking tables now**: deferred with the real auth
  provider (owner decision, ADR-0009) and excluded features (§13). Adding
  them later is additive; no rework of the game tables.

## Consequences

- Dev/test needs no running database: file adapter + in-memory verifier work
  out of the box; PG tests follow the policy in `multiplayer.md` §12.1
  (real PG preferred; documented fallback never claims to prove PG
  concurrency).
- SQL compile-time-checked queries (if the SQLx path is chosen) require a
  database at compile time or `SQLX_OFFLINE` mode — migrations + `.sqlx/`
  offline data committed; the choice between the two is an implementation
  decision at P3-M3.2.
- No direct `tokio-tungstenite` dependency for serving: the WS upgrade runs
  through `axum::extract::ws` (ADR-0006); tokio-tungstenite appears only as a
  dev-dependency for E2E test clients (`multiplayer.md` §12).
- Risk: file-adapter single-process limitation is a real constraint, accepted
  because it is dev/test only and config-gated away from production.
- The rev. 3 changes (D-6…D-10) were **proposals** at design time and were
  **owner-approved 2026-12-15** (review-notes round 45), together with this
  ADR. P3-M3 implementation remains **not authorized** until the owner
  explicitly starts the milestone.

## Revision history

- **rev. 1 (2026-12-08):** file-first MVP — `events.jsonl` append log with
  CRC-framed operation envelopes, `record.json`, `UserRepository`/
  `SessionRepository`/`MatchmakerRepository`, Redis ephemeral role, schema
  `users`/`sessions`/`games`/`game_events`/`game_records`.
- **rev. 2 (2026-12-13):** Phase 2 consolidation. PostgreSQL authoritative;
  file adapter dev/test only (whole-document atomic replacement,
  quarantine-on-corruption, single-process, config-gated); event log,
  `record.json`, Redis, and user/session/matchmaking persistence removed;
  schema reduced to `games`/`game_players`/`game_moves`/`game_commands`;
  `GameRepository` trait with `commit_transition`; retention rules. Aligned
  with `multiplayer.md` rev. 3 §7–§8, §12.1, §13. Status remains Proposed /
  Pending Owner Approval.
- **Rev. 2 notes (2026-12-14/15, Stages 2.5–2.8):** authoritative-contract
  references reconciled and updated (rev. 5 → 6 → 7 → 8). Stages 2.7/2.8
  added schema elements this ADR did not yet carry (`create_requests`,
  `invitation_token_hash`, `invitation_token_encrypted` + the §8.8 envelope)
  and superseded this ADR's trait/schema sketches where they differed. No
  technical content changed in rev. 2 at those stages. Recorded in
  review-notes rounds 24–27.
- **rev. 3 (2026-12-15):** **P3-M3 persistence design finalization
  (documentation only; Proposed — Pending Owner Approval).** Resolves the
  design-review blockers B1–B6: schema updated to **five tables** aligned
  with `multiplayer.md` rev. 9 §7.3; the false "Verified: sqlx 0.9 workspace
  dependency" claim removed (dependency selection is an implementation
  choice); `GameRepository` trimmed to `create_game`/`load_game`/
  `load_active_games`/`commit_transition` with full transaction ownership
  (D-9 — `record_command_result` removed, `list_open_games` deferred to P4);
  durable ack representation specified (versioned JSON `ack_payload`;
  `GameCreated` never stored; accepted no-ops record the unchanged version —
  D-6); rejected-command policy aligned with P3-M2 parity (`outcome`/
  `error_code` removed; persisting rejections would require a new owner
  decision — D-7); file-adapter CreateGame idempotency specified (index at
  `<data>/create_requests/<player_id>/<command_id>.json`, ordered writes,
  orphan quarantine, no multi-file atomicity assumption — D-8); payload-hash
  storage pinned to raw 32-byte `BYTEA` (file: lowercase hex) with the
  canonicalization unchanged (D-10); the invitation-token contract restated
  as **preserved verbatim** with a per-adapter compliance table; PG
  integration-test acceptance requirements listed (§10 above; real PG, not
  mocks; CI mechanism an implementation choice). Status remains **Proposed /
  Pending Owner Approval** — approval of this ADR does not authorize
  implementation; the milestone gate is the roadmap P3-M3 entry. Recorded in
  review-notes round 41.
- **Approval (2026-12-15, review-notes round 45):** ADR-0005 **rev. 3
  owner-approved 2026-12-15**, together with §14A decisions **D-3** and
  **D-6…D-10** (all recorded as approved in `multiplayer.md` and the
  implementation roadmap at the same time). No revision bump: the approved
  text is the rev. 3 text exactly as reviewed. The *proposed* markers in the
  body above are historical (design-time state). **Documentation-only
  approval** — it does not authorize implementation; the P3-M3 milestone
  still requires separate owner authorization per the roadmap gate.
- **rev. 4 (2026-12-16):** **P3-M3 persistence contract amendments
  (documentation only; owner-approved 2026-12-16).** Two corrections from the
  independent P3-M3.1 review (round-48 read-only review; recorded in
  review-notes round 49). **§11 — CreateGame generation and recoverable
  creation result:** the repository generates the new `GameId` **and** the
  invitation token inside the creation transaction (`CreateGameRequest`
  carries no caller-supplied token/hash/game id); `create_game` returns a
  recoverable `CreatedGame { record, invitation_token }` so a same-key/
  same-payload retry replays the **original** identity **and the original
  token value**, including after a restart; same-key/different-payload ⇒
  `DUPLICATE_COMMAND`; missing/invalid recovery key ⇒ fail closed (no
  substitute key, no new retry token, no silent non-recoverable fallback);
  the §5/§8.8 cryptographic contract is preserved verbatim and the D-5
  hash-only boundary is **not** weakened (the plaintext token is transient
  memory only, per the P3-M2 ack-cache precedent). **§12 — Pending
  draw-offer persistence:** the pending draw offer becomes durable
  authoritative state — two nullable `games` columns
  (`pending_draw_offer_player_id`, `pending_draw_offer_created_at_version`)
  with a pair `CHECK` and a composite FK to `game_players(game_id,
  player_id)` enforcing offerer-is-seated; `GameRecord` gains
  `pending_draw_offer: Option<PendingDrawOffer>`; `created_at_version` is the
  version immediately before the offer-creation bump; the offer is cleared
  atomically with the version bump and command record on every clearing
  transition; the file adapter represents the same state. §1 trait sketch,
  §2 schema summary/enforcement model, §5 pointer note, §2 security-invariant
  note, and §10 acceptance list updated accordingly. The rev. 3 text is
  **preserved**; these amendments are additive. **Documentation-only
   approval** — it does not authorize implementation; the delivered P3-M3.1
   artifact is **not accepted** pending the roadmap **P3-M3.1b** conformance
   corrections. Recorded in review-notes round 49.
- **rev. 5 (2026-12-19):** **P3-M3.2 transactional-outbox notification intent
   (documentation only; owner-approved 2026-12-19).** **§13** records
   **OD-1 — Option A: the transactional outbox**: the notification intent is
   committed **inside** the owning transition's PostgreSQL transaction as
   `notification_outbox` rows (six tables, not five), with the normative DDL,
   the `UNIQUE (game_id, version, kind)` / `CHECK (version <> 0 OR kind =
   'event')` constraints, the partial `idx_outbox_head` head index, and the
   head-only `version ASC, (kind = 'snapshot')::int ASC, id ASC` claim order.
   **§1** and **§2** are amended to carry the intent as outbox row data rather
   than an in-transaction marker / post-commit publish, and the enforcement
   model gains the atomicity, one-event-and-one-snapshot-per-version, ordering,
   and no-plaintext-token invariants. **§10** gains the rev. 5 acceptance items
   (rollback leaves no rows; terminal event-before-snapshot claim order under a
   real row lock; claim/lease boundary tests; the version-zero row and
   token-absence test). The four companion amendments are recorded in
   `multiplayer.md` rev. 11 **§14B**: **AM-1** (strict terminal event-before-
   snapshot ordering via two rows in one transaction), **AM-2** (monotonic
   snapshot versions; stale snapshots rejected — an approved amendment),
   **AM-3** (version-zero delivery proposal withdrawn; `create_game` writes an
   ordinary version-zero event row and the token reaches only the private
   `CommandAck::GameCreated`), **AM-4** (per-physical-connection registration,
   snapshot capture, and watermarks; subscription lifetime unchanged). §13 also
   fixes the **M3.2 ↔ P3-M4 completion boundary** (dispatched only after a
   terminal `Written`/`Disconnected` completion per eligible connection), the
   claim/lease/reclaim fencing protocol, the two-statement claim under READ
   COMMITTED, and the rejected alternatives (Option B/C; the withdrawn
    version-zero special delivery). The rev. 3 and rev. 4 text is **preserved**;
    the rev. 5 amendments are additive. **Documentation-only approval** —
    implementation is **not** authorized; the finalized plan is
    `docs/architecture/plans/p3-m3.2-postgres-outbox.md` and the gate is the
    roadmap P3-M3.2 entry. Recorded in review-notes round 55 (§51).
- **Round 56 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Five corrections to the
  Round 55 **contract detail**, all recorded in **§13** and mirrored in
  `multiplayer.md` rev. 11 §6.4/§6.5/§7.3d/§7.4/§14A D-12 and
  `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R56-1 — completion barrier corrected.** The Round 55 wording "dispatched
    after a terminal `Written`/`Disconnected` completion **per** eligible
    connection" was ambiguous and its Round 55 counterpart ("≥1 terminal
    completion") was too weak. §13 now states the rule exactly: dispatch iff
    the eligible set is empty, or **every** eligible connection is terminal
    and **none is `Failed`**; `Failed` is non-terminal, retryable while the
    connection stays registered, and **blocks** the mark. There is no
    partial-success mark.
  - **R56-2 — fencing repaired.** The claim `UPDATE` now returns
    `claim_token`, validated by a **read-back before any registry mutation or
    enqueue**. The Round 55 implication that a stale worker's registry write
    and enqueue are prevented by a failed mark is **withdrawn** — the enqueue
    is fenced by the token validation plus the process-local lock, and the mark
    fences only the dispatched stamp. A remote reclaim between validation and
    enqueue leaves the mark failing and the earlier enqueue an idempotent
    duplicate (AM-2).
  - **R56-3 — delivered watermark.** `W_c` is defined as the highest version
    `v` such that the connection has a terminal completion for **every** row of
    version ≤ `v`, so a connection `Written` for a terminal version's event row
    remains eligible for that version's snapshot row (otherwise it would apply
    the terminal event but never receive the snapshot carrying `result`).
    The eligible set is a **fixed set captured at the dispatch critical
    section**, and a connection with a recorded terminal completion for the row
    being dispatched is excluded from its retry set.
  - **R56-4 — per-connection delivery contract.** Normative in §13 and
    `multiplayer.md` §6.4: FIFO, one message at a time, exactly-once handle
    resolution, a write failure resolves `Failed` and **halts that connection's
    queue** until the earlier message resolves, and close/termination resolves
    every pending handle `Disconnected`. Recovery is **retry**, not gap
    detection (the Round 55 gap-detection claim is withdrawn). The explicit
    liveness trade-off is recorded, and M3.2 test doubles must support a
    **"stuck"** mode.
  - **R56-5 — the outbox is not an event log.** §13 gains an explicit
    clarification: the table stores **delivery** and recovery payloads, is
    keyed by delivery state rather than an append-only event sequence, holds at
    most one event and one snapshot row per version, and has **no
    replay-from-outbox recovery path**. Canonical history remains `games` +
    `game_moves` + `initial_fen`.
  **OD-1 and AM-1…AM-4 are unchanged** — AM-1's decision text is preserved and
  its application is *strengthened* (the ordering now also holds per
  connection). No code, migration, dependency, protobuf, or CI change; **no
  implementation authorized**. Recorded in review-notes round 56 (§52).
- **Round 57 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Two contradictions inside the
  Round 56 **contract detail** are corrected in place, all recorded in **§13**
  and mirrored in `multiplayer.md` rev. 11 §6.4/§7.4 and
  `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R57-1 — channel drain interface and writer contract made exact.** The
    Round 56 `take_all` wording is replaced by a three-operation interface —
    `push` (append under `L_game`), `take_one` (the writer takes exactly one
    message, no lock held), and `resolve_all(completion)` (resolve every queued
    handle exactly once) — and the nine-item per-connection writer contract is
    made explicit: obtain-one, in-flight isolation, success ⇒ `Written` and
    continue, failure ⇒ resolve `Failed` and **halt that connection's drain**
    (resume only on a retry install or close), successors stay queued and
    unresolved, the retry lands ahead of any successors (provably the sole
    entry under head-only claim, so no `push_front` is added), disconnect
    resolves in-flight + queued exactly once `Disconnected`, and
    cancellation/termination resolves in-flight + queued exactly once. This
    supersedes the loose "halts until the earlier message resolves" wording.
  - **R57-2 — eligibility is the delivered watermark alone.** The Round 56
    "exclude a connection with a recorded terminal completion for the row being
    dispatched" rule (R56-3's exclusion sentence) is **withdrawn**. Eligibility
    is `E = { c : c registered AND W_c < V }` **alone**; a connection `Written`
    for a terminal version's event row still has `W_c = V - 1 < V` and remains
    in the retry set for **both** the event row (a duplicate deduplicated per
    AM-2) and the snapshot row. Duplicate-tolerant retry is the sole recovery
    path. The per-connection ordering invariant is enforced by head-only claim,
    the corrected barrier, and the writer halt — **not** by exclusion. Concrete
    per-connection operation sequences are added to the plan (§8.3a) and the
    test matrix is extended (plan §14).
  **OD-1 and AM-1…AM-4 are unchanged** — AM-2's decision text is preserved and
  its application is *strengthened* (duplicate-tolerant retry is the sole
  recovery path; the client-side AM-2 version rule is the only deduplication
  mechanism). No code, migration, dependency, protobuf, or CI change; **no
  implementation authorized**. Recorded in review-notes round 57 (§53).
- **Round 58 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Three contradictions inside
  the Round 56/57 **contract detail** are corrected in place, all recorded in
  **§13** and mirrored in `multiplayer.md` rev. 11 §6.4/§7.4 and
  `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R58-1 — retry ordering made implementable.** The "retry lands **ahead
    of** any successors" claim is **retracted**: with ordinary FIFO `push` a
    retry can only append, never overtake an already-queued successor. The
    invariant is made explicit and normative instead: **at most one outstanding
    outbox message per `(physical connection, game subscription)` channel**,
    enforced by (1) head-only outbox claim (a new message for a row already
    queued under a connection does not exist — the queue holds at most one
    message per row per connection), (2) the completion barrier (a message is
    removed from the queue and its handle resolved only when the message
    reaches a terminal completion), and (3) one message per `(row,
    connection)` per dispatch attempt. The two-message case is therefore the
    **concurrent-worker reclaim overlap** (worker A enqueues, its lease expires
    before completion, worker B reclaims and enqueues the duplicate), fenced by
    the claim-token read-back and mark fencing, deduplicated per AM-2, and
    FIFO-safe because the retry **is** the sole entry. The AM-4 init snapshot is
    the channel's **first frame** — it precedes every outbox row message and is
    not an outbox row message, so "retry ahead of successors" never applies to
    it. The artificial-successor retry sequence in the plan is rewritten to use
    the actual permitted state; failure, retry, duplicate-delivery, and writer-
    halt tests are retained. No `push_front` or fourth channel operation is
    added.
  - **R58-2 — disconnection and writer termination distinguished.** The
    Round 56/57 identification of a dropped `oneshot::Sender` with disconnection
    is **withdrawn**: sender drop alone proves only that the channel/writer is
    gone (cancellation or panic can also drop it). **Actual physical
    disconnect** is defined as the connection lifecycle removing the connection
    under `L_game`, resolving all queued and in-flight completion handles
    exactly once as `Disconnected` — this is the only case in which
    `Disconnected` is a terminal success outcome. An **unexpected writer
    cancellation or panic while the connection is still registered** resolves
    the in-flight handle `Failed` (non-terminal, blocks the mark) and leaves the
    queued handles unresolved until the lifecycle either restarts the writer
    (queued handles retained; drain resumes) or removes the connection (all
    handles resolve `Disconnected`). The writer's join handle is owned by the
    connection lifecycle, which is the only actor that may classify
    disconnection. The all-eligible-terminal barrier is unchanged.
  - **R58-3 — writer wake-up defined race-free.** `ConnectionChannel` carries
    two internal fields, `closed: bool` and a `wakeup: Notify` (state guarded by
    the queue mutex; **not** a fourth public operation — the public interface
    remains exactly `push` / `take_one` / `resolve_all`). Normative rules:
    `push` enqueues under the mutex and then calls `notify_one`; the writer
    checks the queue, takes one message when present, and otherwise blocks on
    `wakeup.wait().await` and re-checks; the close path sets `closed` under the
    mutex and then calls `notify_one`; the writer drains until the queue is
    empty before waiting, so one stored permit per notification suffices and
    there is no lost-wakeup race. Disconnect and cancellation while the writer
    is waiting follow the R58-2 lifecycle rules.
  **OD-1 and AM-1…AM-4 are unchanged** — AM-1's decision text is preserved and
  its application is *clarified* (the ordering invariant now rests on the
  one-outstanding-message invariant rather than a retraction of ordering
  itself); AM-4's application is *clarified* (the init snapshot is the channel's
  first frame). No code, migration, dependency, protobuf, or CI change; **no
  implementation authorized**. Recorded in review-notes round 58 (§54).
- **Round 59 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** One contradiction inside the
  Round 56/57/58 **contract detail** is corrected in place: under the
  concurrent-worker reclaim overlap, worker A's in-flight message can fail
  while reclaiming worker B's same-row duplicate is already queued, so the
  Round 58 unconditional writer halt leaves that duplicate stranded until a
  later lease expiry installs a new message, and the "queue is provably empty
  at retry time" claim is false in that interleaving. All corrections are
  recorded in **§13** and mirrored in `multiplayer.md` rev. 11 §6.4/§7.4, the
  roadmap P3-M3.2 gate, and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R59-1 — invariant wording made exact.** "At most one outstanding outbox
    message" now distinguishes **queued** messages from the writer's
    **in-flight** message. Normal-operation bound: at most one outstanding
    message per `(physical connection, game subscription)` channel.
    Concurrent-reclaim bound: the same channel may additionally hold a bounded
    number of **same-row** duplicates. The bound is **per channel**, not per
    row and not per game; the AM-4 init snapshot remains the channel's first
    frame. The "queue is provably empty at retry time" claim is corrected: a
    same-row reclaim duplicate may already be queued. FIFO and AM-1 ordering
    are preserved.
  - **R59-2 — writer drain continuation after `Failed` (replaces the Round 58
    unconditional halt).** After resolving `Failed`, the writer takes the next
    message once via `take_one()` and compares its **outbox row identity**
    (`game_id`, `version`, `kind` — already carried on `OutboxMessage`; the
    failed identity is a writer-local variable; no interface change, no fourth
    public operation): queue empty ⇒ effective halt (blocks on the wake-up
    notify, connection stays registered, next attempt lease-driven); same row
    identity ⇒ permitted same-row reclaim duplicate ⇒ write and continue;
    different row identity ⇒ legitimate successor of an already-dispatched row
    ⇒ write and continue (reachable only when the failed row's pair aggregate
    reached `Written` via another attempt, since `Failed` is non-terminal and
    blocks the barrier, and `Disconnected` removes the channel); an
    impermissible successor cannot occur under head-only claim — a defensive
    assertion whose violation pushes the message back via `push()` (append) and
    halts. No busy loop: each `take_one()` removes one message and the failed
    message is never retried by the writer.
  - **R59-3 — per-`(row, connection)` outcome aggregation at the barrier.**
    **Any attempt `Written` ⇒ `Written`; else any `Disconnected` ⇒
    `Disconnected`; else `Failed`; else `Pending`.** A stale worker's `Failed`
    never overrides a peer's `Written`; a stale worker's mark attempt returns 0
    rows (token fencing); the writer records each resolution under the
    message's row identity so the barrier reads the aggregate; deduplication
    remains per AM-2.
  **OD-1 and AM-1…AM-4 are unchanged** — AM-1's application *clarified* (the
  drain continuation preserves strict terminal-event-before-snapshot ordering
  under the reclaim overlap); AM-2's application unchanged. No code,
  migration, dependency, protobuf, or CI change; **no implementation
  authorized**. Recorded in review-notes round 59 (§55).
- **Round 60 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Two gaps inside the
  Round 59 **contract detail** are closed in place, all recorded in **§13**
  and mirrored in `multiplayer.md` rev. 11 §6.4/§7.4, the roadmap P3-M3.2
  gate, and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R60-1 — the aggregation rule gains a concrete shared mechanism.**
    Round 59's R59-3 stated *what* the barrier must read but not *how*
    independent completion receivers share per-`(row, connection)` outcomes;
    the independent `oneshot::Sender<Completion>` handles alone carry no shared
    history. §13 now specifies a **process-local `PairCompletionRegistry` owned
    by the game's outbox dispatcher** (M3.2 scope), keyed by the outbox row's
    `UNIQUE (game_id, version, kind)` triple **plus** the physical connection
    identity, with a `PairOutcome` lattice
    `Pending < Failed < Disconnected < Written` and a `changed: Notify`. Seven
    normative rules are added: (1) **registration** — a `Pending` entry for
    **every** `c ∈ E` inside the claim step's `L_game` critical section
    **before** any `push`, as a **monotone merge that is a no-op over an
    existing entry**, so a retry never erases a prior outcome; (2) **reporting**
    — every resolving party (writer success/failure, drain continuation,
    `resolve_all`, and the R58-2 cancellation-while-registered drop
    classification, recorded by the connection lifecycle that owns the writer
    join handle) calls `record(key, outcome)` under the registry mutex
    **immediately after** resolving, then notifies; (3) **merge** — the max
    over the lattice, **monotone and commutative**, so recording order does not
    matter and a stale `Failed` never lowers a peer's `Written`; (4) **barrier
    read** — a short mutex read per captured `c ∈ E` with **no other lock
    held**, an **absent entry is terminal** (unregistered ⇒ `Disconnected` per
    R58-2; registered ⇒ a peer already marked, cleanup (a) ran; absent +
    registered + undispatched **never arises**, asserted in tests), and every
    mutation — record **and** cleanup — notifies; (5) **attempt association** —
    the key is **attempt-agnostic**, per-attempt attribution stays in the
    durable `attempts` field and the claim-token history, and **no fencing is
    added on the record path** (the durable fence remains the token at the
    mark); (6) **cleanup** — (a) the marking worker removes that row's entries
    for all connections under `L_game`, (b) the disconnect critical section
    removes the disconnecting connection's entries under `L_game` (a reconnect
    is a new physical identity per AM-4), (c) lease expiry changes nothing,
    (d) cancellation records `Failed` and the entry persists until resolution
    or cleanup, (e) a restart leaves the registry **empty** with rows
    undispatched and reclaimable — **no durable state required**; a record
    racing a cleanup may re-insert a terminal entry that is never read and is
    removed when its row is marked; (7) **lock order** `L_game` → registry
    mutex → channel mutex, the registry mutex released before `push` and a
    **leaf** on the record path, acyclic, with **no lock held across any await
    or notify**. No new `OutboxMessage` field, no schema change, and **no fourth
    public channel operation** are added — `ConnectionChannel` remains exactly
    `push` / `take_one` / `resolve_all`.
  - **Option B (durable / database-coordinated pair state) evaluated and
    rejected.** Persisting per-`(row, connection)` outcomes would add a schema
    change (against **OD-1**), a transaction-ownership question (the writer
    resolves outside any DB transaction), retry/replay logic, cleanup, and write
    amplification, with **no correctness gain**: under R13 single-instance the
    only consumer of the aggregate is the in-process barrier, and the durable
    source of truth is already the outbox row plus the claim token. The registry
    replaces nothing durable and changes no owner decision; for the eventual
    multi-instance migration (a P4 limitation, R13) a durable or distributed
    coordination would replace the registry behind the **same barrier rule**,
    and the barrier interface does not change.
  - **R60-2 — the reclaim-overlap bound corrected.** The Round 59 claim that
    the concurrent-worker reclaim overlap holds "a **bounded number** of
    same-row duplicates" is **corrected**: the architecture enforces **no
    finite maximum**. The number of same-row messages a channel may hold equals
    the number of dispatch attempts made while prior attempts are outstanding
    (the initial claim plus every reclaim), and the worst case is **unbounded**
    — a stuck writer lets each lease expiry install another same-row duplicate.
    **Correctness is bound-independent:** every duplicate is FIFO-appended
    (`push`, append — never reordered), resolved **exactly once**, and merged
    into the pair aggregate by a monotone, order-independent merge, so an
    unbounded number of duplicates cannot change the aggregate, the barrier
    outcome, or AM-1 ordering, and exactly **one** registry entry exists per
    `(row, connection)` regardless of attempt count. Bounding is **operational
    only**: lease length and worker count (IC-6), the barrier wait bound
    (IC-9), `attempts` alerting (IC-10), and — in P3-M4 — `send_timeout` and
    half-open detection closing a stuck connection. The corrected claim is
    applied wherever the Round 59 wording appears (§13, `multiplayer.md`
    §6.4/§7.4, roadmap gate, plan §3.3/§3.4/§8.3).
  **OD-1 and AM-1…AM-4 are unchanged** — AM-1's application is *preserved*
  (the ordering argument is bound-independent and rests on head-only claim plus
  the barrier); AM-2's application unchanged (duplicate delivery remains
  idempotent). **R13 single-instance/process-local limitation unchanged** — the
  registry is process-local and is not claimed to provide multi-instance
  safety. The **M3.2 ↔ P3-M4 boundary is unchanged** (the registry is M3.2
  scope). No code, migration, dependency, protobuf, or CI change; **no
  implementation authorized**. Recorded in review-notes round 60 (§56).

- **Round 61 corrections (2026-12-19 — documentation only, *within* rev. 5;
  no revision bump; no owner decision changed).** Two races inside the Round 60
  **contract detail** are closed in place, all recorded in **§13** and mirrored
  in `multiplayer.md` rev. 11 §6.4/§7.3d/§7.4, the roadmap P3-M3.2 gate, and
  `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
  - **R61-1 — the barrier wake-up protocol corrected (R62-1/R62-2 verified
    against Tokio 1.54.2).** The Round 60 rule 4 claim that "every mutation —
    record **and** cleanup — notifies, so no terminal transition is missed and a
    waiting barrier always wakes" is **necessary but not sufficient**. Exact
    `tokio::sync::Notify` semantics, **verified against Tokio 1.54.2** (`Cargo.lock`;
    the IC-5 verification step for this protocol is discharged):
    `notify_waiters()` wakes **only waiters already registered** at the call
    instant and performs **no wake-up and stores no permit** when none are
    registered; `notify_one()` wakes at most one waiter and otherwise stores
    **exactly one** permit; **`Notify::notified()` registers the returned
    `Notified` for `notify_waiters()` delivery at creation** (the future captures
    the `notify_waiters_calls` counter and is guaranteed to receive a
    `notify_waiters()` wake-up as soon as it has been created, even before polled
    or enabled — the R61 claim "not registered until polled or `enable()`d" is
    **wrong** for `notify_waiters()`); `Notified::enable()` is **optional**,
    registers only for `notify_one()`, and requires `Pin<&mut Self>` because
    `Notified` is **`!Unpin`**; **`Notified` is fused**; and **there is no
    `Notified::disable()` in 1.54.2** — unregistration happens on **drop**. A
    `record` or cleanup issued **between** a barrier's aggregate read and the
    **creation** of its `Notified` is therefore **lost**, and the barrier blocks
    until IC-9. The barrier uses an **create-before-read** protocol: create the
    `Notified` **before** the aggregate read (creation registers it for
    `notify_waiters()`), `await` it only while the aggregate is still `Pending`
    *(superseded by R63-1: the wait predicate is `N ≠ ∅` — any aggregate
    non-terminal, `Pending` **or** `Failed`);
    use a **fresh** future each iteration, and **re-read after every wake-up** —
    the notify is an **edge hint** and the aggregate is the **authoritative state**.
    `notify_waiters()` is **required** and `notify_one()` is **rejected** (one
    stored permit cannot serve N barrier waiters; the R58-3 single-permit channel
    argument does not transfer because that notify has exactly one consumer per
    channel). No lock is held across the create, the read, or the await.
    Rejected alternatives recorded: `notify_waiters()` alone (Round 60),
    `notify_one()` alone, a `watch`-based generation counter (equivalent but
    adds a reactive field, a per-read comparison, and a new invariant — **not
    adopted**), and tombstones.
  - **R61-2 — entry retirement corrected.** The Round 60 rule 6(e) allowance
    that a record racing a cleanup "may re-insert a terminal entry … removed by
    cleanup (a) when its row is marked — bounded" is **false for a marked row**:
    a row is marked **exactly once**, so cleanup (a) never runs again and a
    re-inserted entry would be a **permanent orphan**. `record` is corrected to
    **merge-if-present, drop-if-absent** (absent ⇒ dropped, no entry, no
    notify), and **registration is the sole creator of entries**. Absence means
    the pair was already retired by cleanup (a) (row marked) or cleanup (b)
    (connection unregistered), both of which already notified, so dropping loses
    **no wake-up and no information**. **No tombstones, no new field, no new
    lock, no lock-order change** — `record` stays a registry-mutex **leaf** and
    retirement keeps `L_game` → registry mutex. Each key is **created at most
    once and removed at most once** per process lifetime (a marked row is never
    re-registered; a different row is a different `version`/`kind` key; a
    reconnect is a **new physical identity** per AM-4, hence a new
    `ConnectionId`), which **proves** the registry is bounded by the number of
    **live** `(row, connection)` pairs — upgrading the Round 60 "bounded" claim
    from an assertion to a consequence of the lifecycle. Rule 4's "absent ⇒
    terminal" and the invariant "absent + registered + undispatched never
    arises" remain sound.
  - **R61-3 — twelve required interleaving tests** are added to the plan's test
    matrix (§14, normative), each stating the expected registry state, barrier
    result, mark result, and cleanup result: (1) notify between the aggregate
    read and the would-be wait; (2) notify before waiter registration;
    (3) multiple barrier waiters observing one terminal transition (distinguishing
    `notify_waiters` from `notify_one`); (4) `Written` then stale `Failed` before
    mark; (5) `Written` → mark → cleanup → delayed stale `Failed` (record
    dropped, no orphan); (6) disconnect → cleanup → delayed writer/lifecycle
    report; (7) record racing **row** retirement, both lock-acquisition orders;
    (8) record racing **connection** retirement, both orders; (9) repeated late
    reports (N = 3/8/20) never recreate entries, registry size == live pairs;
    (10) a valid peer's `Written` visible until the mark decision; (11) no
    snapshot overtakes an unresolved terminal event for duplicate counts 2/3/8,
    no IC-9 timeout when all outcomes are known; (12) no handle or notification
    silently lost (exactly one resolution per taken handle, every retirement
    notifies, every wake re-reads, no `Notified` waiter left registered after
    deciding).
  **OD-1 and AM-1…AM-4 are unchanged** — the corrections are contract details
  of the Round 60 mechanism; the aggregation rule (R59-3), the registry key and
  lattice (R60-1), the registration rule, and the cleanup rules are unchanged in
  substance, only the "re-insert" allowance is withdrawn and the wake-up
  protocol is made race-free. **R13 single-instance/process-local limitation
  unchanged.** The **M3.2 ↔ P3-M4 boundary is unchanged**. **No new IC** is
   introduced: IC-9 still bounds the barrier wait and its existing condition
   ("the barrier must not hold `L_game` across the wait") is preserved. No code,
   migration, dependency, protobuf, schema, or CI change; **no implementation
   authorized**. Recorded in review-notes round 61 (§57).
 - **Round 62 corrections (2026-12-19 — documentation only, *within* rev. 5;
   no revision bump; no owner decision changed).** The Round 61 barrier wake-up
   **protocol** had the right ordering objective but an invalid normative Rust
   example and an incorrect description of `tokio::sync::Notify`. The exact API
   is verified against **Tokio 1.54.2** (`Cargo.lock` pins `1.54.2`; the IC-5
   verification step for this protocol is discharged), and all wording is
   reconciled across §13 above, `multiplayer.md` rev. 11, the roadmap P3-M3.2
   gate, and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
   - **R62-1 — the Tokio 1.54.2 `Notified` contract corrected.** `Notified` is
     `!Unpin`, so `Notified::enable()` requires a `Pin<&mut Notified>`;
     `changed.notified()` **creates** the future, and Tokio guarantees it
     receives every `notify_waiters()` call made **after creation** even before
     the future is polled or enabled; `Notified::enable()` registers the future
     for `notify_one()` only and is **not required** for `notify_waiters()`
     wake-ups; a completed `Notified` future is **fused** (later polls return
     `Ready` immediately) so it cannot be reused as a new wait; and **no
     `Notified::disable()` exists** — unregistration happens on **drop**. The
     Round 61 claim that a `Notified` future "is not registered for
     `notify_waiters()` until polled or enabled" and the R61-3 wording
     "registers via `enable()`" are therefore **withdrawn**.
   - **R62-2 — the protocol renamed "enable-before-read" → "create-before-read".**
     The future must be **created** (`changed.notified()` + `tokio::pin!`)
     **before** the aggregate read on every iteration; `enable()` may be
     retained when the notification strategy also uses `notify_one()`, but it is
     not required for `notify_waiters()`; a **fresh future per iteration** (or an
     explicit documented reset of the pinned future) replaces polling a completed
     future again; the authoritative aggregate is **re-read after every
     wake-up**; and **no registry mutex or other lock is held across the create,
     the read, or the await**. A notification before the read is harmless (the
     read observes the terminal state and the iteration breaks without awaiting);
     a notification between the read and the await is received because the future
     was created before the read; and the next iteration cannot reuse a completed
     future because it is fused. **The no-lost-wakeup guarantee is not weakened**
     — Round 61's ordering objective is preserved.
   - **R62-3 — test-wording corrections and a new implementation-level test
     list.** The Round 61 R61-3 rows that said "registers via `enable()`" and
     "disable()" are rewritten: a `Notified` created **before** the read drops its
     future, and one created **after** the notify captures the post-notify counter
     so the barrier reads `Written` and proceeds. **Ten planned-not-executed
     implementation-level tests** are added to the plan §14: (1) notification
     after creation but before the read; (2) notification after the read but
     before the await; (3) multiple waiters awakened by one `notify_waiters()`;
     (4) a wake-up followed by a second wait using a fresh future; (5) a
     spurious/unrelated wake-up while the aggregate remains `Pending`; (6) a
     terminal aggregate discovered on the next read without awaiting; (7)
     cancellation while the waiter is enabled or awaiting; (8) no repeated
     polling of a completed `Notified` future; (9) no lock held across the await;
     (10) no IC-9 timeout when the aggregate is terminal and the notification is
     delivered.
   **Preserved:** OD-1 transactional outbox; AM-1…AM-4; R13
   single-instance/process-local limitation; R59-3 shared pair aggregation; R60-1
   `PairCompletionRegistry` ownership and monotone aggregation; R60-2 unbounded
   overlap; R61-1's race **conclusion** (a notify between the read and the
   would-be wait is lost); R61-2 merge-if-present/drop-if-absent retirement; the
   existing lock order (`L_game` → registry mutex → channel mutex); and the
   M3.2 ↔ P3-M4 boundary. **No new IC** is introduced — the Round 60 barrier
   interface, the IC-9 wait bound, and the no-lock-across-await rule are
   unchanged. No code, migration, dependency, protobuf, schema, or CI change;
   **no implementation authorized**. Recorded in review-notes round 62 (§58).
 - **Round 63 corrections (2026-12-19 — documentation only, *within* rev. 5;
   no revision bump; no owner decision changed).** The completion barrier's
   **wait condition** was stated inconsistently with the Round 56 rule that
   `Failed` is **non-terminal**. Several descriptions said the barrier awaits
   "only while the aggregate is still `Pending`"; under that wording a barrier
   observing `Failed` would **exit the loop** with a non-satisfied state and
   abandon the row **before an overlapping retry** could merge `Written` into the
   same entry. Reconciled across §13 above, `multiplayer.md` rev. 11, the
   roadmap P3-M3.2 gate, and `docs/architecture/plans/p3-m3.2-postgres-outbox.md`:
   - **R63-1 — barrier wait predicate.** The wait condition is **"any aggregate
     is non-terminal (`Pending` or `Failed`)"**, i.e. `N = {c ∈ E : A(c) ∈
     {Pending, Failed}}` is non-empty (`N ≠ ∅`) — **not** "the aggregate is
     `Pending`". §13 now defines four mutually exclusive states: **(1)
     satisfied** (`E` empty, or `N = ∅`) ⇒ attempt the fenced mark; **(2)
     waiting on `Pending`** ⇒ do not mark, keep waiting, bounded by IC-9;
     **(3) waiting on `Failed`** ⇒ do not mark, **keep waiting**, bounded by
     IC-9, for an overlapping attempt's `record` to merge
     `Written`/`Disconnected` into the **same** entry (lattice max), which moves
     that connection from `N` to `T` and notifies `changed`; **(4) wait bound
     exceeded (IC-9)** ⇒ `resolve_all(Failed)` on queued handles, then abort the
     cycle **without marking** — the row stays undispatched and reclaimable, and
     **no `Failed` aggregate is treated as a successful terminal completion**.
   - **R63-2 — one predicate, not two.** "Every eligible connection terminal
     (`Written`/`Disconnected`)" and "none has reported a retryable `Failed`"
     are the **same** condition under the lattice
     `Pending < Failed < Disconnected < Written`: `Failed` is non-terminal, so
     `N = ∅` already excludes it. The "Completion boundary" paragraph below is
     restated as a single predicate. The Round 56 phrasing is retained as
     historical text.
   - **R63-3 — no `Failed → Pending` reset.** Registration over an existing
     entry is a **no-op** (rule 1): over `Failed` it leaves `Failed`; over a
     terminal outcome it preserves it. This is **distinct** from the `record`
     path (R61-2: merge-if-present, drop-if-absent). A retry never erases a
     prior outcome, and a stale re-registration cannot mask a peer's `Written`.
   **Preserved:** OD-1 transactional outbox; AM-1…AM-4; R13
   single-instance/process-local limitation; the outcome lattice and monotone
   merge (R59-3, R60-1 rules 1–3); R60-1 ownership and key shape; R60-2 unbounded
   overlap and bound-independent correctness; R61-1 wake-up race conclusion and
   R61-2 retirement; the R62 **create-before-read** protocol (only its wait
   **predicate** changes); the existing lock order (`L_game` → registry mutex →
   channel mutex); and the M3.2 ↔ P3-M4 boundary. **No new IC** is introduced —
   IC-9 still bounds the barrier wait, its existing condition ("the barrier must
   not hold `L_game` across the wait") is preserved, and no lock is held across
   the create, the read, or the `await`. No code, migration, dependency,
   protobuf, schema, or CI change; **no implementation authorized**. Recorded in
   review-notes round 63 (§59).
 - **Round 65 amendment (2026-12-20 — documentation only, *within* rev. 5;
   no revision bump; one new owner decision, OD-12).** The lifecycle/result
   invariant is **amended** by owner approval: a game holds a non-`NULL` result
   **exactly when** its lifecycle is `Finished` **or** `Archived` —
   `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`
   (`multiplayer.md` **§14C**). `Finished` requires a result; the non-terminal
   states (`WaitingForPlayers`, `Ready`, `Active`) require `result IS NULL`;
   **archival is a post-finish transition that retains the original result** —
   it never creates, clears, or changes a result; the `result` enum is
   unchanged (`white_win`, `black_win`, `draw`, `cancelled`). A SQL `CHECK`
   enforces the relationship and the application transition logic preserves it.
   - **Applied in place here:** the §8 enforcement-model restatement (the
     `CHECK` now covers both terminal states) and §8 Retention (archival
     retains the result recorded at `Finished`); the §7 file-adapter corruption
     check is restated in the same terms.
   - **Consistency with delivered code:** the corrected `CHECK` was already
     committed and pushed in `d8d617c` in `crates/game-server/migrations/
     0001_init.sql` (line 18), with four real-PostgreSQL tests in
     `crates/game-server/tests/schema.rs`. This entry reconciles the documents
     to that delivered constraint; **no migration is rewritten, no second
     migration is added, and no history is reset, amended, or force-pushed.**
   **Preserved:** OD-1 (transactional outbox) and AM-1…AM-4 verbatim; D-1…D-12
   and §14 decisions #1–#7 unchanged; the §13 outbox/barrier contract and the
   Round 56–63 corrections; owner decision #3 (no automatic archival or
   deletion, §8 above); the §7.6 pruning rule; the §7 single-process limitation;
   and the M3.2 ↔ P3-M4 boundary. **No `Finished → Archived` transition is
   implemented**; no code, dependency, protobuf, or CI change beyond the
   already-committed migration correction. **No implementation authorized;
   P3-M3.2 is not claimed complete.** Recorded in review-notes round 65 (§60).