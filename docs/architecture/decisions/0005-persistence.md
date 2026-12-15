# ADR-0005 — Persistence: PostgreSQL Authoritative; File Adapter Dev/Test Only; No Redis

- **Status:** Proposed
- **Date:** 2026-12-08 (rev. 2: 2026-12-13)
- **Supersedes:** rev. 1 (2026-12-08) — file-first MVP with `events.jsonl`
  append log, `record.json`, `UserRepository`/`SessionRepository`/
  `MatchmakerRepository`, and a Redis ephemeral role.
- **Authoritative contract:** `docs/architecture/multiplayer.md` rev. 8 §7
  (persistence), §8 (transactions/idempotency), §13 (exclusions). Where this
  ADR and `multiplayer.md` disagree, `multiplayer.md` wins. (Stage 2.5:
  the header previously cited rev. 4 while the Context below cited rev. 3;
  both now cite the current contract rev. 5; Stage 2.6: rev. 5 → rev. 6;
  Stage 2.7: rev. 6 → rev. 7; Stage 2.8: rev. 7 → rev. 8. No technical
  content changed — but note that
  Stage 2.7 adds schema elements this ADR's durable store will carry: the
  `create_requests` table and the `games.invitation_token_hash` /
  `games.invitation_token_encrypted` columns (multiplayer.md §7.3/§8.8,
  P3-M3 scope), and Stage 2.8 pins their representations (`invitation_token_hash`
  is `BYTEA` of exactly 32 digest bytes; `invitation_token_encrypted` is the
  §8.8 AES-256-GCM envelope); folding them into this ADR's normative text
  happens at its next revision, if the owner approves it.)

## Context

Durable data in the initial release: **games only** — game record, seats,
ordered move history, and command records (idempotency). Verified: sqlx 0.9
workspace dependency. The project brief requires provider switching to never
silently destroy or overwrite data.

Phase 2 consolidation (transcript §Phase 2; `multiplayer.md` rev. 8;
consolidation landed at rev. 3) supersedes the rev. 1 model:

- The **append-only operation-envelope log** (`events.jsonl`, `game_events`
  table, CRC framing, class-A/B/C recovery) is replaced by **relational
  rows + transactions**: `games`, `game_players`, `game_moves`,
  `game_commands` (`multiplayer.md` §6.5, §7.3).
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

### 1. Repository abstraction in `game-server`

```text
trait GameRepository: Send + Sync {
  async fn create_game(...) -> Result<GameRecord, RepoError>
  async fn load_game(game_id) -> Result<Option<GameRecord>, RepoError>
  async fn list_open_games(...) -> Result<Vec<GameSummary>, RepoError>
  async fn commit_transition(transition: Transition) -> Result<CommitResult, RepoError>
      // the multiplayer.md §8.2 transaction, as one atomic unit
  async fn record_command_result(...) -> Result<(), RepoError>
}
```

`Transition` bundles the lifecycle change, move row(s), version bump,
command outcome, and notification intent so the whole thing commits (or
rolls back) together. Async trait (`async-trait`); domain/session code
depends only on the trait. Domain models (`chess-models`) are kept separate
from any DB row types inside the adapters. Both adapters implement the same
trait; session logic never learns which adapter is active.

### 2. Schema v1 (PostgreSQL; mirrored by the file adapter document)

Four tables — `games`, `game_players`, `game_moves`, `game_commands` — with
the exact DDL, constraints, and invariant-enforcement table in
`multiplayer.md` §7.3–§7.4. Summary of the enforcement model:

| Invariant | Enforcement |
|---|---|
| `Finished ⇔ result IS NOT NULL` | `CHECK` constraint + transaction logic (§8.2 step 10) |
| Move indices unique & ordered | `UNIQUE (game_id, ply)`; `ply` allocated under the game-row lock |
| Monotonic version | compare-and-swap `UPDATE ... WHERE current_version = expected` — defensive persistence safeguard against unexpected concurrent modification; the normal stale-command rejection is the step-9 expected-version check against the locked row (`multiplayer.md` §8.3) |
| Unique seats / one player per seat | `UNIQUE (game_id, color)`, `UNIQUE (game_id, player_id)` |
| Idempotency keys | `UNIQUE (game_id, player_id, command_id)` — a **DB constraint**, mandatory because an app-level lookup alone is vulnerable to concurrent duplicates; the post-lock re-lookup (§8.2 step 5) closes the retry race, the constraint is the defensive backstop; a `23505` violation aborts the transaction, which is rolled back and re-run in a fresh transaction with the idempotency lookup (§8.4) |
| History ↔ version consistency | move row + `game_commands` row share `resulting_version`, inserted atomically in one transaction |

- sqlx 0.9 with **SQLx migrations** (`sqlx::migrate!`, migrations checked in
  under `crates/game-server/migrations/`). No separate migration tool in MVP.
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

### 3. File adapter (dev/test only)

- **Layout:** one JSON document per game at `<data>/games/<game_id>.json`
  containing the game record, players, ordered moves, and command records;
  plus `<data>/_meta/format` (layout version + provider id). The rev. 1
  `events.jsonl` / `record.json` split is superseded by whole-document
  replacement.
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
  ply uniqueness/contiguity, version consistency, `Finished ⇔ result`).
  **Load fails; the file is preserved byte-for-byte; the game is
  quarantined** (no session created); a structured report (game id, path,
  failing check, expected-vs-actual) is logged. Recovery code **never**
  truncates, rewrites, renames-away, or silently repairs; resuming requires
  explicit operator action. (Carries forward the rev. 2 preservation policy
  in simplified form; the CRC-framing/class-A-B-C log machinery is superseded
  by whole-document atomic replacement.)
- **Single-process limitation:** no cross-process locking; two server
  processes sharing a data directory have undefined behavior. Documented,
  not mitigated. **Config validation rejects the file adapter when the
  production flag is set.**
- **Restart recovery:** on boot, load games with non-terminal state and
  reconstruct each deterministically — `ChessGame::reconstruct_from_fen(
  initial_fen)` then apply each UCI in `ply` order (chess-core); the rebuilt
  aggregate must equal the state the snapshot reports at `current_version`
  (`multiplayer.md` §7.5).

### 4. Retention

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
  be considered later only if operational evidence justifies it).

### 5. Provider switching safety (the no-data-loss rule)

- Selection is config (`STORAGE_PROVIDER`); both adapters implement the same
  trait; config validation rejects the file adapter under the production flag.
- Providers **refuse to initialize** over an unrecognized/incompatible layout
  (fail-fast with a clear error; never `create_dir_all` + overwrite).
- Switching is an **explicit operator migration**: documented
  `export file → postgres` commands, versioned formats, dry-run + checksum
  report. No implicit migration, ever.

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
- sqlx compile-time-checked queries require a database at compile time or
  `SQLX_OFFLINE` mode — migrations + `.sqlx/` offline data committed.
- No direct `tokio-tungstenite` dependency for serving: the WS upgrade runs
  through `axum::extract::ws` (ADR-0006); tokio-tungstenite appears only as a
  dev-dependency for E2E test clients (`multiplayer.md` §12).
- Risk: file-adapter single-process limitation is a real constraint, accepted
  because it is dev/test only and config-gated away from production.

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
- **Rev. 2 note (2026-12-14, Stage 2.5):** authoritative-contract reference
  reconciled — header cited `multiplayer.md` rev. 4 while the Context cited
  rev. 3; both now cite rev. 5 (Stage 2.5 documentation reconciliation).
  No technical content changed; no revision bump. Recorded in review-notes
  round 24.
- **Rev. 2 note (2026-12-14, Stage 2.6):** authoritative-contract reference
  updated (`multiplayer.md` rev. 5 → rev. 6). Stage 2.6 touched §4.2–§4.5,
  §6.2/§6.4, §9.6, and §14A — §7/§8 unchanged except the §9.6 hashing
  contract this ADR's durable store will store (SHA-256 over the raw 32
  decoded token bytes, domain-separated; P3-M3 scope already covered it).
  No technical content changed; no revision bump. Recorded in review-notes
  round 25.
- **Rev. 2 note (2026-12-15, Stage 2.7):** authoritative-contract reference
  updated (`multiplayer.md` rev. 6 → rev. 7). Stage 2.7 changed §7.3 (the
  `create_requests` table; `games.invitation_token_hash` +
  `games.invitation_token_encrypted` columns), §7.4, and §8 (new §8.8 —
  CreateGame idempotency and ack recovery), which extend this ADR's
  durable-store scope at P3-M3; the schema sketch and `GameRepository`
  description in this ADR were written before those additions and are
  superseded by `multiplayer.md` §7.3/§8.8 where they differ. No technical
  content changed in this ADR; no revision bump — the fold-in happens at
  this ADR's next revision if approved. Recorded in review-notes round 26.
- **Rev. 2 note (2026-12-15, Stage 2.8):** authoritative-contract reference
  updated (`multiplayer.md` rev. 7 → rev. 8). Stage 2.8 pinned two schema
  representations this ADR's durable store will carry:
  `games.invitation_token_hash` is PostgreSQL `BYTEA NOT NULL` holding
  exactly 32 digest bytes (raw SHA-256 output, no textual encoding), and
  `games.invitation_token_encrypted` is the §8.8 AES-256-GCM envelope
  (61-byte `BYTEA`: key-version ‖ 96-bit CSPRNG nonce ‖ ciphertext ‖
  128-bit tag, AAD-bound to `game_id` + creator + `command_id`). The rev. 7
  "byte-for-byte" ack-replay wording is replaced by the semantic replay
  contract. This ADR's schema sketch predates these elements and remains
  superseded by `multiplayer.md` §7.3/§8.8 where they differ. No technical
  content changed in this ADR; no revision bump — the fold-in happens at
  this ADR's next revision if approved. Recorded in review-notes round 27.
