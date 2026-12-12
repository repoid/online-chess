# ADR-0005 — Persistence: Repository Traits; File MVP → PostgreSQL; Redis Ephemeral-Only

- **Status:** Proposed
- **Date:** 2026-12-08

## Context

Durable data: users, sessions, games (history + active state for recovery).
Ephemeral: presence, matchmaking, future event relay. Verified: sqlx 0.9.1
(2026-11-18), redis 1.8.4 stable / 2.0.0-rc (redis-rs, BSD-3-Clause),
tokio-tungstenite 0.30.0. The project brief requires provider switching to
never silently destroy or overwrite data.

## Decision

### 1. Repository traits in `game-server`

```text
UserRepository      — users, credentials, guest flag
SessionRepository   — session tokens, ws-ticket issuance bookkeeping
GameRepository      — operation-envelope append (one or more events
                      atomically, multiplayer.md §7.3), snapshot load,
                      GameRecord upsert, query (finished games,
                      unfinished-for-recovery)
MatchmakerRepository— queue ops (MVP: in-memory impl)
```

Async traits (`async-trait`); domain/session code depends only on traits.
Adapters selected at startup by validated config + Cargo features
(`storage-file` default, `storage-postgres`, later `matchmaker-redis`).

### 2. MVP provider: files

- Layout: `<data>/users/`, `<data>/sessions/`, `<data>/games/<id>/events.jsonl`
  + `record.json` on terminal state; a `_meta/format` file records layout
  version.
- Durability rules — **two write classes, per ADR-consistent model with
   multiplayer.md §7.3**:
   1. **`events.jsonl` appends** — guarded by a **per-game writer mutex**
      (a registry keyed by game id): independent games persist concurrently;
      per-`server_seq` ordering is guaranteed by the single `GameSession`
      task, not by the lock. One framed record per **operation envelope**
      (multiplayer.md §7.3: ≥1 events with consecutive seqs, e.g. outcome
      D's `move` + `draw_claim_failed`): `<len>:<crc32>\t<json>\n` — length
      **and** CRC-32 checksum both verified, alongside terminator, parse,
      and the seq/version chain, before any record is folded. Recovery
      (round 9, multiplayer.md §7.3 decision table): the log is validated
      **read-only** first. An incomplete trailing envelope is **automatically
      truncated only when independent evidence from the log itself proves the
      operation was never acknowledged**: the preceding record is complete
      and valid; the tail starts immediately after its `\n` terminator; the
      tail's readable header prefix declares `base_server_seq` equal to the
      last valid folded `server_seq` (class A-verifiable). If evidence
      criteria are not met (class A-ambiguous), or a **complete** record has
      bad length/CRC/JSON/structure (class B), or any chain/semantic
      inconsistency (class C), the load fails with a game/offset/class report,
      the original log is preserved byte-for-byte in place, no session/writer
      is created for that game, and resumption requires operator restoration
      from backup/manual repair — acknowledged history is never silently
      truncated or discarded. (Round 8's "incomplete trailing envelope ⇒
      always truncate" rule is superseded.) CRC-32 detects corruption; it is
      not an anti-tampering guarantee.
      `append_operation` is idempotent on `op_id` (identical retry ⇒
      no-op returning persisted seqs; conflicting payload ⇒ loud
      `error(persistence)`) — identical semantics in the PG provider.
  2. **Record/snapshot/metadata replacement** (`record.json`, snapshot
     cache, user/session files, `_meta/format`) — **atomic replacement**,
     POSIX procedure:
     1. write the temp file;
     2. `fsync` the temp file — **content durability**;
     3. `rename` temp → target — **atomic visibility**: readers see the old
        or the new file, never a partial;
     4. `fsync` the **parent directory** — **directory-entry durability**:
        the rename is itself a directory mutation and only survives power
        loss once the directory has been fsync'd. Without step 4, a power
        cut can revert or lose the rename even though the file contents
        were durable.
     The three guarantees are deliberately distinct: *visibility* is
     atomic on POSIX **and** Windows (`MoveFileExW(..., REPLACE_EXISTING)`);
     *content durability* is `fsync`/`FlushFileBuffers` on both; *rename
     durability* is the explicit step-4 directory fsync on POSIX, while on
     Windows the directory entry is flushed by NTFS's own metadata/journal
     handling — there is no separate directory-fsync call, so Windows
     rename durability is **delegated to the filesystem's journaling and
     is not claimed to equal the POSIX procedure**. No cross-platform
     guarantee is overstated here.
     Rename-based writes need no game-log lock and never block an
     unrelated game's append.
  Durability guarantee is unchanged from either model: the operation
  envelope is fsync'd/committed before ack/broadcast (multiplayer.md
  §7.2–7.3 — ack ⇒ whole operation durable; multi-event atomicity comes
  from envelope framing / the PG transaction, not fsync alone). (An earlier revision said "single
  global tokio mutex around all file IO"; that over-serialized independent
  games and is superseded by this two-class model.)
- Why files first: zero infrastructure for development and single-node
  deployment; the JSONL event log is *exactly* the authoritative structure
  the protocol already appends to; recovery-by-replay is trivial.

### 3. Production provider: PostgreSQL (sqlx)

- sqlx 0.9 with **SQLx migrations** (`sqlx::migrate!`, migrations checked in
  under `crates/game-server/migrations/`). No separate migration tool in MVP.
- Schema v1: `users`, `sessions`, `games` (metadata + status + clocks),
  `game_events` (append-only, `(game_id, seq)` unique, `op_id` per
  operation envelope), `game_records`.
- Transactions for atomic operations (finish + record + stats; and every
  multi-event operation envelope — all its `game_events` rows insert in
  one transaction, multiplayer.md §7.3).
- `GameRepository::append_operation(envelope)` semantics identical across
  providers — session logic never learns which adapter is active:
  all-or-nothing per envelope (file: framed length+CRC record + fsync;
  PG: one transaction), idempotent on `op_id`, loud on conflicting
  duplicate (multiplayer.md §7.3).

### 4. Redis: ephemeral roles only (later phase)

- Presence, matchmaking queue, cross-node event relay (multiplayer.md §9).
- Redis *persistence* (RDB/AOF) is explicitly **not** a durability strategy
  for game data; if Redis persistence mode is ever enabled it is a cache,
  and the durable path remains PG/file. Documented caveat per the brief's
  storage-provider rule.

### 5. Provider switching safety (the no-data-loss rule)

- Selection is config (`STORAGE_PROVIDER`) + feature flag; both adapters
  implement the same traits.
- Providers **refuse to initialize** over an unrecognized/incompatible
  layout (fail-fast with a clear error; never `create_dir_all` + overwrite).
- Switching is an **explicit operator migration**: documented
  `export file → postgres` / `import postgres → file` commands, versioned
  formats, dry-run + checksum report. No implicit migration, ever.

## Consequences

- MVP needs no running database for dev; `dx serve` + file provider works
  out of the box.
- sqlx compile-time-checked queries require a database at compile time or
  `SQLX_OFFLINE` mode — migrations + `.sqlx/` offline data committed.
- No direct `tokio-tungstenite` dependency for serving: the WS upgrade runs
  through `axum::extract::ws` (ADR-0006 D-1); tokio-tungstenite appears only
  as a dev-dependency for E2E test clients (multiplayer.md §10).
- Risk: file provider write amplification under load. Accepted (MVP scale;
  PG is the escape hatch).