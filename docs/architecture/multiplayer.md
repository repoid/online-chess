# Multiplayer Architecture

> Status: **Proposed — rev. 2** (post architecture review)
> Companions: [overview.md](overview.md),
> [decisions/0006-protocol-and-auth.md](decisions/0006-protocol-and-auth.md),
> [decisions/0005-persistence.md](decisions/0005-persistence.md)

Sections: §1 scope/topology · §2 transport · §3 actor model · §4 connection
lifecycle & authentication · §5 protocol, sequences, idempotency · §6 clocks
· §7 persistence, durability & recovery · §8 errors · §9 scaling seams ·
§10 test plan.

---

## 1. Scope and topology

- The **server is the sole authority**: game state, legality, clocks, event
  sequence, and persistence. Clients send **intents** and render events.
- One server process (ADR-0001) hosts Dioxus SSR/server functions, the
  custom axum router, and `game-server`.
- Both entry paths — HTTP server functions (`packages/api`) and the
  WebSocket upgrade — share **one `GameRegistry` instance** via the single
  `Arc<AppState>` (overview.md §5). No path constructs its own registry.

## 2. Transport

- **WebSocket** `GET /ws/game` (axum route, `axum::extract::ws`
  — axum 0.8 re-exports tungstenite types; the upgrade is handled by axum,
  so `game-server` needs **no direct `tokio-tungstenite` dependency** for
  serving; a client-side tungstenite dep may appear only as a *dev*-dependency
  for integration tests).
- **Server functions** (Dioxus fullstack) for request/response operations:
  game create/join/invite, lobby queries, profiles, ticket issuance.
- No HTTP polling for game updates (root AGENTS.md rule).
- Rationale for plain axum WS over Dioxus fullstack's stream helpers:
  symmetric command/event framing, per-game routing, upgrade-time ticket
  consumption, and independence from the Dioxus client API (ADR-0001
  option C analysis).

## 3. Actor model

- `GameRegistry` owns a map `GameId → GameHandle`; each active game is one
  **`GameSession` tokio task** with channels:
  - inbound: player commands (from WS connections), system commands
    (clock expiry, matchmaking result, AI move request),
  - outbound: events to the session's `EventSink` (WS broadcaster +
    persistence + future cross-node relay behind one trait).
- Sessions are created/joined through the registry, never directly from
  handlers — this is the seam that keeps single-node and future
  multi-node ownership identical at the call site.
- Inactive sessions are suspended (state persisted, task dropped) and
  reloaded on demand (reconnect, clock recovery).
## 4. Connection lifecycle and authentication

### 4.1 Upgrade-time authentication (resolves the ticket contradiction)

Authentication happens **once, during the HTTP upgrade — not in the first
WebSocket message**:

1. Client obtains identity:
   - **Web:** the session cookie is sent automatically with the upgrade
     request (same-origin WSS). No ticket needed.
   - **Desktop/mobile WebView:** if cookie state is unavailable/unreliable
     (platform spike, platform-support.md), the client calls an authenticated
     server function `issue_ws_ticket(game_id_hint)` and connects to
     `wss://host/ws/game?ticket=<t>`.
2. The upgrade handler resolves identity **before** `WebSocketUpgrade`
   completes: cookie session lookup, or ticket lookup in `TicketStore`.
   - Ticket consumption is **atomic**: `TicketStore` is a mutex/sharded map
     with `remove_if_valid(ticket)` — one lookup, one removal, TTL ~30 s.
     Two concurrent upgrades presenting the same ticket: exactly one wins;
     the loser gets HTTP 401.
   - Tickets are bound to `(user_id, optional game_id_hint)` and a
     single-use nonce.
3. On success the server **binds `ConnectionId → authenticated user_id`**
   in the connection state. Failure ⇒ the upgrade fails with HTTP 401
   (handshake failure, before any message exists).
4. **The `hello` message carries no identity.** It carries join intent and
   sync state only (§5.3). Client-supplied identity fields anywhere in the
   protocol are ignored by the server.

**Log exposure:** the ticket travels in a query string, which access logs
may record. Mitigations: (a) tickets are single-use with ~30 s TTL — a
logged ticket is worthless almost immediately; (b) the upgrade route logs
with the `?ticket=` query redacted (`tracing` field filter on `/ws/game`);
(c) ticket values are high-entropy random (≥128 bits). Documented accepted
residual risk (review-notes.md).

### 4.2 Connection state machine (client `GameConnection`)

```text
Connecting ──upgrade ok──▶ HelloSent ──welcome──▶ Syncing ──(snapshot|events)──▶ Live
     ▲                        │                     │                            │
     │                    401/err               gap/overflow                   socket drop
     │                        ▼                     ▼                            ▼
  (backoff retry)          Failed ◀──────────── Resyncing ◀──(hello last_seq)──┘
```

- `hello` may be sent on any (re)open: `{ game_id?, last_seq }`.
- Server replies `welcome` (+ first event batch) and, if the session was
  suspended, reloads it from storage first.
- Client persists `(game_id, last_seq)` locally for resume across restart.

### 4.3 Reconnection

- One session per game supports N connections; a reconnecting player
  replaces prior connections with the same `user_id` (older ones receive a
  `replaced` event; spectators may coexist).
- Server keeps a short **grace window** (e.g., 30 s, config) before
  emitting disconnect effects (clock pause policy, abort checks) so a
  reconnect lands in the same session.
---

## 5. Protocol, sequences, idempotency

### 5.1 Envelope (v1, JSON)

Every frame is one envelope; unknown fields are ignored, unknown `type`s in
the *server→client* direction are logged and skipped (forward compatibility),
unknown types *client→server* are protocol errors. Envelope fields:
`v` (protocol version), `type`, `id?`, and a `body`.

```text
client → server:  hello | cmd | ping
server → client:  welcome | event | ack | snapshot | pong | error
```

`cmd` body: `{ cmd_id: uuid, game_id, expected_pos?, kind, payload }` where
`kind` ∈ `move{from,to,promotion?} | resign | draw_offer | draw_accept |
draw_claim{rule: threefold|fifty_move, move?: {from,to,promotion?}} | ...`.
`expected_pos` is the client's current **position version** (§5.2) and is
present on position-dependent kinds (`move`, `draw_claim`); it is absent on
kinds with no position precondition (resign, offers). The `draw_claim`
`move` field carries the **intended move** for an intended-move claim; its
absence means a current-position claim (§5.7).

### 5.2 Identifier semantics (defined precisely)

| Identifier | Owner | Scope | Purpose |
|---|---|---|---|
| `ConnectionId` | server | per connection | routing, `replaced` events, logs |
| `cmd_id` | **client** | per client session | **idempotency key**: ack correlation + duplicate suppression |
| client `seq` | client | per game | `hello.last_seq` — highest server **event** `seq` the client has applied |
| server event `seq` | server | **per game**, monotonic from 1 | total order of **all** authoritative events; resync anchor; ack watermark |
| `pos_version` | server | **per game**, monotonic from 0 | **position/game-status version**: increments *only* on state-changing events (`start`, `move`, `resign`, `draw_result`, `draw_claimed`, `timeout`) — **not** on clock ticks, presence, or other non-mutating events. Staleness anchor for `move` commands and optimistic-move checks |
| `ack` | server | per command | `{ cmd_id, ok \| error, applied_seq?, applied_pos? }` — echoed `cmd_id`, so the client correlates without counting |

**Two versions, distinct roles.** Event `seq` orders *every* authoritative
event and is the resync/watermark anchor (`hello.last_seq`, deltas,
snapshots). `pos_version` orders only *position/game-status-changing*
events. Consequences: a clock tick, presence change, or draw-offer event
advancing `seq` must **never** make a client's pending `move` stale — move
staleness is judged solely by `expected_pos` vs `pos_version`. `hello`,
deltas, and acks still track `seq`; snapshots carry both.

### 5.3 hello / welcome / sync decision

- Client sends `hello { game_id?, last_seq? }` after upgrade (and on every
  reopen).
- Server replies `welcome { connection_id, server_time, protocol v }`.
- **Snapshot vs. delta decision (server-side, exact):**
  - `game_id` absent → no game yet (lobby mode); nothing to sync.
  - `last_seq` absent, or `last_seq == 0`, or the server no longer retains
    events from `last_seq + 1` (retention window/pruning) → **full
    `snapshot`** (authoritative state + `as_of_seq` + `pos_version`).
  - Retained events `last_seq+1 ..= current_seq` exist → **delta**: those
    events only, in order.
  - `last_seq > current_seq` (client ahead — corrupt/bogus) → full snapshot.
- The client applies events until its local `seq` equals `as_of_seq`, then
  enters `Live`. Optimistic moves are re-checked against the snapshot:
  divergence ⇒ rollback to server state (overview §6).

### 5.4 Command pipeline (server, per command)

```text
recv cmd
 → authenticate connection (bound user)          [§4.1]
 → idempotency check: cmd_id already applied?   → replay stored ack, stop
 → duplicate in-flight cmd_id (same conn)?      → reject error(dup_in_flight)
 → seat check: user ∈ seats of game?
 → status check: game Active?  (per-kind rules, e.g. resign needs Active)
 → turn check (move kinds): color to move == user's seat?
 → stale check (position-dependent kinds, i.e. `move`):
      cmd.expected_pos != pos_version → error(stale, {pos_version})
      (compared against the POSITION version, not event seq — clock/presence
       events never make a move stale; the move is NOT auto-replayed)
 → legality check via chess-core (authoritative)
 → draw_claim kinds: claim validation (§5.7) — simulated on a copy of
      position/history; authoritative state mutates only per the outcome
      (A/B/C: never; D: the intended move is played)
 → PERSIST event (fsync — §7) → append + assign seq
      (state-changing kinds also bump pos_version)
 → in-memory state update (session)
 → broadcast event to sink; store ack; send ack to command's connection
```

**Acknowledgements:** every `cmd` gets exactly one `ack` (or a protocol
error). `applied_seq` + `applied_pos` let the client fold the ack into its
event watermark **and** confirm/refresh its optimistic-move position
version. Fire-and-forget commands are not used in v1.

### 5.5 Duplicates, stale commands, evicted idempotency entries

- **Duplicate `cmd_id`** within the per-session idempotency cache (last N
  applied commands, N configurable, default 256) ⇒ cached ack replayed,
  **command not re-executed**.
- **After cache eviction:** a replayed old `cmd_id` falls through to the
  normal pipeline and is rejected by the *semantic* checks — turn check
  (opponent already moved) or stale `expected_pos` — so it can never apply
  twice. At-most-once *application* is guaranteed by the pipeline checks;
  the cache only guarantees at-most-once *ack* semantics. Documented
  honestly: an evicted duplicate produces a *rejection ack*, not a replayed
  success ack.
- **Duplicate events on the client:** client discards any event with
  `seq <= last_applied` (network replay, resync overlap).
- **Stale command:** `expected_pos` ≠ current `pos_version` ⇒
  `error(stale, {pos_version})`; the client rolls back its optimistic move,
  applies what it missed (delta by `seq`, else snapshot), and the player may
  replay — no server-side auto-replay. An unrelated event that advanced
  `seq` but not `pos_version` never triggers this.
- **Optimistic-move interplay:** the client applies the move locally and
  bumps its `pos_version`; `ack(ok)` with `applied_pos` confirms it; on
  `error(stale)` — or a post-reconnect `pos_version` mismatch in the
  snapshot/welcome — the optimistic move rolls back to server state
  (overview §6). Reconnect sync is anchored on `seq` (hello/deltas);
  `pos_version` only gates further moves.

### 5.6 Ping/pong

Client `ping` every ~25 s; server `pong`. Server also pings; pong timeout
(2× interval) closes the connection (dead-socket detection). Idle timeout
configurable.

### 5.7 Draw claims — threefold repetition & fifty-move rule

FIDE Laws of Chess, Article 9: **§9.2** (fifty-move claim), **§9.3**,
**§9.5** (repetition claims — §9.5.1 current position, §9.5.2 intended
move, §9.5.3 incorrect-claim penalty). In online play the **server acts as
arbiter**. Both rules are **claimable, not auto-applied** (standard FIDE:
neither ends the game on its own; overview §4). The server sets claimable
flags after each move (overview §4 precedence step 3), but flags never
terminate the game — only a **granted claim** does.

**Command:** `draw_claim { rule: threefold | fifty_move, move? }`
- `move` absent ⇒ claim against the **current position** (§9.5.1).
- `move` present ⇒ claim against the position **after the intended move**
  (§9.5.2). The intended move is claim metadata — see the outcome table.

**Turn ownership:** only the player **to move** may claim, in both modes.
Claim by the other player ⇒ outcome **B** (`not_to_move`).

**Server-side validation (chess-core; authoritative state is only ever
*read*, and simulated on a copy):**

```text
 1. standard checks (§5.4): auth, idempotency, seat, Active
 2. turn ownership: claimer's color == side to move?      → else outcome B
 3. target position:
      no intended move  → the current position
      intended move     → check legality (turn + facade legality check);
                          replay into a COPY of Position + GameHistory;
                          target = the copy's resulting position
                          illegal/malformed move            → outcome B
 4. evaluate on the target position:
      threefold  → count occurrences (placement + side to move + castling
                   + ep rights; the target itself counts as one occurrence)
      fifty_move → halfmove clock ≥ 100 ?
      threshold met → outcome A;  else → outcome C (no intended move)
                   or outcome D (legal intended move)
```

**Outcomes (FIDE §9.5.2 / §9.5.3):**

| Outcome | Condition | Events appended | Board / history | `pos_version` |
|---|---|---|---|---|
| **A. Granted** (§9.5.2) | threshold met — current **or** intended-move mode | single terminal `draw_claimed { rule, claimer, intended_move? }` — **no `move` event** | **unchanged** — intended move is never played | +1 (terminal draw event) |
| **B. Rejected, no state change** | illegal/malformed intended move, or wrong player | **none** (ack only) | unchanged | unchanged |
| **C. Failed current-position claim** (§9.5.3) | threshold not met on the current position | record event `draw_claim_failed { rule, claimer, reason }` | unchanged (no move made) | unchanged |
| **D. Failed intended-move claim, legal move** (§9.5.3) | intended move legal, threshold not met | `move` event, then record `draw_claim_failed { rule, claimer, intended_move, reason }` | the move **is played** | +1 (move event) |

**A — granted (both modes, FIDE §9.5.2):** the game is **immediately drawn
and the intended move is NOT played**. The authoritative position — board
placement, side to move, castling rights, en-passant square, halfmove
counter — and `GameHistory` are preserved **exactly as they were before the
claim**; the intended move is recorded only as claim metadata inside the
`draw_claimed` event. An intended-move grant therefore emits **no `move`
event** — `pos_version` increments once, via the terminal `draw_claimed`
event (status change), not as though a move had been applied.
`GameStatus → Finished(Draw)`; normal persist → memory → broadcast →
ack(`ok`, `applied_seq`, `applied_pos`).

**B — rejected, no state change:** illegal or malformed intended move, or
wrong player ⇒ `error` ack with reason (`illegal_intended_move |
not_to_move`); no event, no log entry, no broadcast; board, history, `seq`,
`pos_version` unchanged. *Compliance note:* FIDE §9.5.3 governs incorrect
claims whose intended move was **legal** (outcomes C/D); the illegal-move
and wrong-player rejections are our explicit rule (OTB equivalent: the
arbiter rules the claim inadmissible) — documented so §9.5.3 compliance is
not overstated.

**C — failed current-position claim (FIDE §9.5.3):** the game **continues
without a move**; a record event `draw_claim_failed { rule, claimer,
reason }` is appended (`reason: no_repetition | halfmove_below_threshold`);
the **opponent receives +2 minutes** (§6 clocks). Record events do not
increment `pos_version` (no position/status change; clocks are not a
`pos_version` input).

**D — failed intended-move claim, legal move (FIDE §9.5.3):** the intended
move **is made** — a normal `move` event (`pos_version` +1) — followed by
the record event `draw_claim_failed { rule, claimer, intended_move,
reason }`; the opponent receives **+2 minutes**.

**Time penalty (§9.5.3):** +2 min to the opponent's remaining time on
outcomes C and D. Clocks are server-authoritative (§6); the penalty is
applied by the clocks module **within the same persist step** as the claim
events (one fsync, one ack). Where a claim path ever ships before clocks
are enabled, the penalty is recorded as metadata on the `draw_claim_failed`
event (`penalty_secs: 120`) and in the ack, and applied when clocks are
live — an explicit, recorded deferral, not a silent omission.

**Staleness/status interactions:** claims carry `expected_pos` and pass the
§5.4 staleness check; a claim arriving after a terminal condition already
arose fails the Active status check (e.g. mate was delivered first — mate
wins); a granted claim ends the game before any further precedence
evaluation.

**Reconnect:** outcomes A–D all flow through the event log with normal
`seq` assignment; `hello.last_seq` deltas reproduce them exactly — a client
reconnecting after outcome D replays the `move` event followed by the
`draw_claim_failed` record event.
---

## 6. Clocks (server-authoritative)

- Clock state lives in the session: remaining time per side + timestamps of
  the last clock-affecting event (move made, increment applied, pause).
- **Time source:** `tokio::time::Instant` (monotonic) for in-process tick
  arithmetic; **wall clock (`SystemTime`) only for persisting timestamps**
  and for recovery math (§7.4) — monotonic instants are meaningless after a
  restart.
- Tick loop: one timer per active game wakes at `min(remaining, tick
  granularity)` (granularity 250 ms internal; 1 s display); expiry emits a
  `timeout` event through the same pipeline as moves (persist → broadcast).
- Flag falls only while it is that side's turn; pause rules: no connections
  within grace window (§4.3) ⇒ clock paused (config); correspondence
  controls use per-move day budgets, no ticking.
- Recovery after restart: `remaining_at_last_event ± (wall-clock delta
  since last_event, clamped by config max_offline_recharge` — a reconnected
  player never gains more than the configured cap. Exact clamp value is a
  gameplay/config decision recorded in review-notes.md.

---

## 7. Persistence, durability, and recovery

### 7.1 What is written

Per game, an **append-only event log** is the single source of truth:

```text
events.jsonl     — one JSON envelope per event: {seq, type, body, wall_ts}
record.json      — written once on terminal state (finished/aborted)
_meta/format     — layout version + provider id
```

Snapshots for fast load are a *cache* of the log (rebuildable); the log is
authoritative in both file and PostgreSQL providers (PG: `game_events`
table, `(game_id, seq)` unique).

### 7.2 Durability guarantee (exact wording)

**An event is fsync'd to storage before its `ack` is sent and before it is
broadcast.** Therefore: ack received ⇒ event durable ⇒ present after any
crash. Broadcast ordering is *after* persistence, never before — so a crash
between persist and broadcast loses nothing durable; on recovery the event
is replayed from the log to waiting/reconnecting clients via their `seq`
watermark.

- Cost accepted: one fsync per move. Chess games are move-sparse (seconds
  between moves); cheap at MVP scale. Batched/async fsync is a future
  optimization with a *weaker* guarantee and would be an explicit documented
  downgrade.
- **Partially written event (torn tail):** JSONL with `\n` terminators — a
  crash mid-write leaves a truncated last line. Recovery: parse lines, stop
  at the first line that fails to parse or lacks a terminator, truncate the
  file there (logged). Since fsync precedes ack, no *acked* event can sit
  in a torn tail.

### 7.3 Atomicity of a transition (validate → persist → memory → broadcast)

- Validation and the memory update happen **inside the single `GameSession`
  task** — one owner, no lock contention: the session applies a command,
  awaits `append_event(...)` (fsync'd), then updates its in-memory state,
  then emits to the sink. A crash after fsync but before the memory update
  is fine: recovery replays the log from scratch.
- If persistence *fails* (disk error) the command is rejected with
  `error(persistence)` — in-memory state is untouched (the memory update is
  sequenced after the persist await).
- Per-game writer serialization: **one file-writer mutex per game** (not
  global) — games are independent; per-game serialization keeps unrelated
  games from queueing behind each other. The ordering that matters is
  per-`seq`, guaranteed by the session task itself.
- File-write classes (file provider): **event-log appends** hold the
  per-game writer lock; **record/snapshot/metadata replacement**
  (`record.json`, snapshot cache, user/session files) uses atomic
  temp → `fsync`(file) → `rename` → **`fsync`(parent dir)** (POSIX; the
  Windows equivalent and its caveats are documented in ADR-0005 §2 —
  rename visibility is atomic on both platforms, explicit directory-entry
  durability is POSIX-only) and needs **no** game-log lock — rename is
  atomic, so an independent game and a metadata write never block each other.
- PG provider: `append_event` runs in a transaction with the unique
  `(game_id, seq)` constraint; a duplicate-key violation on retry means the
  event was already persisted (idempotent append).

### 7.4 Crash recovery sequence

1. Boot: load `_meta/format`; scan games with non-terminal state.
2. Per unfinished game: replay `events.jsonl` into a fresh session (truncate
   torn tail first); rebuild position **and** `GameHistory` (Zobrist hashes
   for repetition — rebuilt by replaying, not stored separately); restore
   clocks with the §6 clamped wall-clock delta.
3. Sessions load **lazily** (on reconnect/relevance), not all at boot,
   bounded by config.
4. Clients reconnect with `hello.last_seq`; the delta/snapshot rule (§5.3)
   delivers exactly what they missed — this is the recovery path for a crash
   between persistence and broadcast.

### 7.5 Duplicate commands after restart

The idempotency cache is **in-memory per session** and not persisted in
MVP. After a restart, a replayed `cmd_id` misses the cache and hits the
semantic checks (§5.5): rejected as stale/out-of-turn rather than applied
twice. Accepted guarantee: at-most-once application holds; replayed-success
-ack only holds within a session's lifetime. Persisting ack'd `cmd_id`s is
a later refinement if telemetry shows it matters.
---

## 8. Errors

```text
GameCommandError (typed, server)      protocol mapping
----------------------------------    -------------------------------
NotInGame / NotSeated                 error(not_seated)
WrongStatus                           error(wrong_status)
NotYourTurn                           error(not_your_turn)
NotToMove (draw claim by non-mover)   error(not_to_move)
Stale { pos_version }                 error(stale)
IllegalMove                           error(illegal_move)
IllegalIntendedMove (draw claim)      error(illegal_intended_move)
NoRepetition / HalfmoveBelowThreshold error(no_repetition |
                                      error(halfmove_below_threshold))
DuplicateInFlight                     error(dup_in_flight)
Persistence                           error(persistence)  [logged, alertable]
Protocol (bad envelope/version)       close(4000+) or error(protocol)
```

Client behavior per error is a property of the error code (rollback vs
resync vs dismiss) — a table in client code, not scattered handlers. All
errors carry `game_id` + `seq` context for logs.

Note: claim failure reasons split per outcome (§5.7) — `not_to_move`,
`illegal_intended_move` arrive as **outcome B** (error ack, no events);
`no_repetition` / `halfmove_below_threshold` arrive inside a successfully
processed command whose events are outcomes **C** or **D**; the ack then
reports the failure reason plus the `applied_seq`/`applied_pos` of the
events that outcome appended (B is the only outcome with none).

---

## 9. Scaling seams (future distribution — designed, not built)

**Target shape (later, when needed):** multiple game-server nodes; each
connection lives on exactly one node; games are *owned* by one node at a
time; durable state in shared PG; Redis for presence/ownership/relay.

| Concern | MVP (single node) | Future (multi-node) | Change type |
|---|---|---|---|
| Game → node ownership | implicit (all local) | ownership map in Redis; session task lives on owner node | **new** (registry gains ownership lookup) |
| Connection routing | local WS | load balancer (sticky or gateway); node→node relay for remote conns | **new** transport behind `EventSink` |
| Cross-node event delivery | in-process sink | Redis pub/sub channel per game; sink fans out to local conns + relay | **replacement of `EventSink` impl only** |
| Node failure | process restart | owner dies → another node claims game from durable log; sessions reload lazily (§7.4) | recovery path exists; claim protocol **new** |
| Session recovery after failure | replay log | same replay, triggered by ownership claim | unchanged logic |
| Idempotency cache | in-memory per session | same (owner-local); cross-node duplicates are rare and semantically rejected (§5.5) | acceptable as-is |
| Durable storage | file (single node) | PostgreSQL (already required for the PG phase) | **already decided** |
| Redis role | none (ephemeral in-memory queue) | presence, ownership, matchmaking, relay — still **ephemeral**; PG stays durable | unchanged principle |

**Honest statement:** horizontal scaling *will* require new components
(ownership protocol, gateway/relay). What the MVP preserves is that none of
them leak into `GameSession` logic or the protocol — they slot in behind
`GameRegistry`, `EventSink`, and the repository traits. We do not claim
zero-change distribution.

---

## 10. Test plan

| Level | Tests |
|---|---|
| Unit (chess-core) | perft (startpos d1–5, Kiwipete d1–4 — exact FEN + values in roadmap P1); castling, en passant, promotion; threefold/fivefold via `GameHistory`; 50/75-move incl. **mate-takes-precedence**; FIDE 5.2.2 dead positions (K+N+N v K **not** auto-drawn); draw-claim detection (§5.7): current-position and intended-move modes on a history copy, illegal-move detection, board invariance on evaluation; SAN/PGN round-trips |
| Unit (game-server) | command pipeline matrix (seat/status/turn/stale/dup/evicted-dup); seq assignment; snapshot-vs-delta decision; clock expiry + recovery clamp; idempotency cache; **draw-claim outcomes A–D (§5.7): grant emits no `move` event and leaves the board unchanged, failed intended-move claim plays the move (+2 min penalty), failed current-position claim appends only the record event, `pos_version` increments only when a move is actually applied** |
| Integration (in-proc axum) | upgrade auth: cookie ok, ticket ok, ticket replay ⇒ 401, expired ticket ⇒ 401; hello/welcome; reconnect replaces connection; ping/pong; protocol error mapping; **claim-outcome replay across reconnect (delta reproduces the identical event flow)** |
| E2E (two real WS clients, tokio-tungstenite dev-dep) | full game to checkmate; drop/reconnect mid-game with delta sync; drop + server restart with snapshot resync; duplicate cmd_id after ack loss |
| **Browser E2E (MVP phase P4)** | Dioxus web client + server host: two browser contexts play a complete game online; reconnect after refresh — **belongs to the playable-MVP milestone, not post-MVP** |