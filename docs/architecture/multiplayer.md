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
| client `seq` | client | per game | `hello.last_seq` — highest `server_seq` the client has applied (client-local name for the same watermark) |
| `server_seq` | server | **per game**, monotonic from 1 | **Total order of persisted events**: increments by exactly 1 for *every* persisted event (including record events such as `draw_claim_failed` and terminal events); never reused, gapless within a game's log (see the operation-envelope rule, §7.3). Resync anchor and ack watermark. Wire names carrying it: event `seq`, `hello.last_seq`, snapshot `as_of_server_seq`, ack `applied_server_seq` — all are the same `server_seq` watermark |
| `pos_version` | server | **per game**, monotonic from 0 | **Chess-position version only** (round 6 — replaces the round ≤5 "position/game-status" definition): increments by exactly 1 **iff the authoritative chess position changes**, which in this protocol happens iff exactly one move is applied (a normal `move`, outcome D's move, a move that also ends the game). Invariant: `pos_version` equals the number of moves applied so far. It does **not** increment on terminal-status events (`draw_claimed`, `resign`, `draw_result`, `timeout`, abort), on `start` (creation sets it to 0, the initial position), on clock ticks, presence, penalty-ledger changes, or any other non-position event. Staleness anchor for position-dependent commands (`move`, `draw_claim`) and optimistic-move checks |
| `game_version` | server | **per game**, monotonic from 0 | **Non-position game-state version** (new in round 6): increments by exactly 1 per persisted non-position state transition — `start` (Waiting→Active), terminal-status transitions (`draw_claimed`, `resign`, `draw_result`, `timeout`, abort, and a move event that itself ends the game), each `draw_claim_failed` (clock-penalty ledger insertion, §5.7), and each deferred `clock_penalty_applied` (§5.7). Pure position moves that do not end the game do not increment it. Creation sets it to 0. Carried in snapshots/acks so clients can observe status/penalty-ledger changes; it is **not** a staleness gate (see below) |
| `ack` | server | per command | `{ cmd_id, ok \| error, applied_server_seq?, applied_pos_version?, applied_game_version? }` — echoed `cmd_id`, so the client correlates without counting. The `applied_*` fields report the versions **after** the command's operation envelope (§7.3) is applied; they are omitted when the command appended no event (outcome B, §5.7) |

**Three versions, distinct roles.** `server_seq` orders *every* persisted
event and is the resync/watermark anchor (`hello.last_seq`, deltas,
snapshots). `pos_version` counts *applied moves only*. `game_version`
counts *non-position game-state transitions only* (status changes and
penalty-ledger changes). Consequences: a clock tick, presence change,
draw-offer event, `draw_claim_failed` record event, or terminal status
change advancing `server_seq` (and possibly `game_version`) must **never**
make a client's pending `move` stale — move/draw-claim staleness is judged
solely by `expected_pos` vs `pos_version`. `hello`, deltas, and acks still
track `server_seq`; snapshots carry all three versions. Per-outcome
`pos_version`/`game_version`/`server_seq` effects for draw claims are
tabulated in §5.7.

### 5.3 hello / welcome / sync decision

- Client sends `hello { game_id?, last_seq? }` after upgrade (and on every
  reopen).
- Server replies `welcome { connection_id, server_time, protocol v }`.
- **Snapshot vs. delta decision (server-side, exact):**
  - `game_id` absent → no game yet (lobby mode); nothing to sync.
  - `last_seq` absent, or `last_seq == 0`, or the server no longer retains
    events from `last_seq + 1` (retention window/pruning) → **full
    `snapshot`** (authoritative state + `as_of_server_seq` + `pos_version`
    + `game_version` + pending clock penalties/applied penalty ledger,
    §5.7). `as_of_server_seq` always lands on an operation-envelope
    boundary (§7.3) — never mid-operation.
  - Retained events `last_seq+1 ..= current server_seq` exist → **delta**:
    those events only, in order.
  - `last_seq > current server_seq` (client ahead — corrupt/bogus) → full
    snapshot.
- The client applies events until its local `seq` equals `as_of_server_seq`,
  then enters `Live`. Optimistic moves are re-checked against the snapshot:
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
  → stale check (position-dependent kinds, i.e. `move` and `draw_claim`):
       cmd.expected_pos != pos_version → error(stale, {pos_version})
       (compared against the POSITION version only — never `server_seq`,
        never `game_version`; clock/presence/penalty/status events never
        make a move or claim stale; the move is NOT auto-replayed)
  → legality check via chess-core (authoritative)
  → draw_claim kinds: claim validation (§5.7) — simulated on a copy of
       position/history; authoritative state mutates only per the outcome
       (A/B/C: never; D: the intended move is played)
  → PERSIST operation envelope (fsync/commit — §7.3): assign consecutive
       `server_seq` values inside the envelope; a move-bearing event bumps
       `pos_version` once per applied move; status/penalty-ledger events
       bump `game_version` (§5.2, §5.7 outcome table)
  → in-memory state update by folding the envelope (session)
  → broadcast the envelope's events to sink; store ack; send ack
    (with applied_server_seq / applied_pos_version / applied_game_version)
    to the command's connection
```

**Acknowledgements:** every `cmd` gets exactly one `ack` (or a protocol
error). `applied_server_seq` + `applied_pos_version` +
`applied_game_version` let the client fold the ack into its event watermark
**and** confirm/refresh its optimistic-move position version and
status/penalty-ledger version. For multi-event operations (outcome D) the
`applied_*` fields report the versions **after the whole envelope**;
`applied_server_seq` is the envelope's last event's `server_seq`.
Fire-and-forget commands are not used in v1.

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
  `server_seq <= last_applied` (network replay, resync overlap).
- **Stale command:** `expected_pos` ≠ current `pos_version` ⇒
  `error(stale, {pos_version})`; the client rolls back its optimistic move,
  applies what it missed (delta by `server_seq`, else snapshot), and the
  player may replay — no server-side auto-replay. An unrelated event that
  advanced `server_seq` and/or `game_version` but not `pos_version` (clock
  tick, presence, `draw_claim_failed`, terminal status) never triggers this.
- **Optimistic-move interplay:** the client applies the move locally and
  bumps its *predicted* `pos_version` (+1); `ack(ok)` with
  `applied_pos_version` confirms or corrects it; on `error(stale)` — or a
  post-reconnect `pos_version` mismatch in the snapshot/welcome — the
  optimistic move rolls back to server state (overview §6). Reconnect sync
  is anchored on `server_seq` (hello/deltas); `pos_version` only gates
  further position-dependent commands; `game_version` is observational
  (status/penalty sync) and never gates a move or claim.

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
       threefold  → count occurrences of the target's RepetitionKey (below;
                    the target itself counts as one occurrence)
       fifty_move → halfmove clock ≥ 100 ?
       threshold met → outcome A;  else → outcome C (no intended move)
                    or outcome D (legal intended move)
```

**Repetition identity (`RepetitionKey`, chess-core — FIDE position sameness):**
threefold/fivefold counting compares positions by this key, and nothing else:

```text
RepetitionKey = {
  piece_placement,         // every piece: square, color, type
  side_to_move,
  castling_availability,   // the set of castling rights (K/Q/k/q) still
                           // available — rights not yet lost because the
                           // king/rook has moved or been captured,
                           // regardless of whether castling is legal to
                           // play *this* turn (e.g. while in check)
  en_passant_availability  // Some(target_square) ONLY if at least one legal
                           // en-passant capture exists in this position;
                           // otherwise None
}
```

Excluded from the key: halfmove clock and fullmove number (the fifty-move
rule reads the halfmove clock separately), clocks, and move history beyond
the position itself.

**En-passant normalization (critical):** a FEN representation records an
en-passant target square after *every* double pawn push, whether or not any
pawn can capture it — and even when a capture looks possible but is illegal
(e.g. the capturing pawn is pinned, or the capture would expose its own king
to discovered check). That recorded FEN square is **not** part of repetition
identity. The key carries `Some(square)` **only where an en-passant capture
is legally available** (a pawn of the side to move can capture en passant
and doing so is legal); otherwise it carries `None`, so two positions
differing only in a non-capturable/illegal FEN en-passant square are the
**same** position for repetition, while positions differing in a genuinely
available en-passant capture are **different**. `GameHistory`'s Zobrist hash
is computed over this normalized key (the en-passant hash component is mixed
in only under the same condition) — if the rules library's raw hash includes
the FEN en-passant square unconditionally, the facade normalizes (legality
of an en-passant capture is decided by chess-core move generation, including
pins/discovered checks), because history management is application-owned
(overview §4). Test cases: roadmap P1 ("Repetition identity").

**Outcomes (FIDE §9.5.2 / §9.5.3)** — version effects per §5.2 (`pos_version`
= applied-move count; `game_version` = non-position transitions;
`server_seq` advances once per persisted event):

| Outcome | Condition | Events appended (one operation envelope, §7.3) | Position change | `server_seq` | `pos_version` | `game_version` |
|---|---|---|---|---|---|---|
| **A. Granted** (§9.5.2) | threshold met — current **or** intended-move mode | single terminal `draw_claimed { rule, claimer, intended_move? }` — **no `move` event** | **No** — intended move is never played | +1 | **Unchanged** | +1 (Active→Finished) |
| **B. Inadmissible** | illegal/malformed intended move, or wrong player (`not_to_move`) | **none** (ack only) | No | unchanged (no persisted event) | **Unchanged** | unchanged |
| **C. Failed current-position claim** (§9.5.3) | threshold not met on the current position | record event `draw_claim_failed { rule, claimer, reason, penalty }` | No (no move made) | +1 | **Unchanged** | +1 (penalty-ledger insertion) |
| **D. Failed intended-move claim, legal move** (§9.5.3) | intended move legal, threshold not met | `move` event, then record `draw_claim_failed { rule, claimer, intended_move, reason, penalty }` — consecutive `server_seq` values inside one envelope | **Yes — exactly one move** | +2 (one per event) | **+1 exactly once** (the move) | +1 (penalty-ledger insertion; the `move` event itself adds none unless it also ends the game) |

**A — granted (both modes, FIDE §9.5.2):** the game is **immediately drawn
and the intended move is NOT played**. The authoritative position — board
placement, side to move, castling rights, en-passant square, halfmove
counter — and `GameHistory` are preserved **exactly as they were before the
claim**; the intended move is recorded only as claim metadata inside the
`draw_claimed` event. An intended-move grant therefore emits **no `move`
event** and leaves the chess position unchanged, so **`pos_version` is
unchanged** (round 6: the terminal status transition increments
`game_version`, never `pos_version`).
`GameStatus → Finished(Draw)`; persist (one-event envelope) → memory →
broadcast → ack(`ok`, `applied_server_seq` = the `draw_claimed` seq,
`applied_pos_version` = unchanged pos_version, `applied_game_version` =
prior +1).

**B — inadmissible, no state change:** illegal or malformed intended move,
or wrong player ⇒ `error` ack with reason (`illegal_intended_move |
not_to_move`); no event, no log entry, no broadcast; board, history,
`server_seq`, `pos_version`, and `game_version` all unchanged (the ack
carries no `applied_*` fields). *Compliance note:* FIDE §9.5.3 governs
incorrect claims whose intended move was **legal** (outcomes C/D); the
illegal-move and wrong-player rejections are our explicit rule (OTB
equivalent: the arbiter rules the claim inadmissible) — documented so
§9.5.3 compliance is not overstated.

**C — failed current-position claim (FIDE §9.5.3):** the game **continues
without a move**; a record event `draw_claim_failed { rule, claimer,
reason, penalty }` is appended (`reason: no_repetition |
halfmove_below_threshold`); the **opponent receives +2 minutes** (§6 clocks,
penalty ledger below). The chess position is unchanged, so `pos_version`
is unchanged; the penalty-ledger insertion increments `game_version` (+1)
and the event increments `server_seq` (+1). Because `pos_version` did not
move, the claimer's next move with the same `expected_pos` is **not**
stale.

**D — failed intended-move claim, legal move (FIDE §9.5.3):** the intended
move **is made** — a normal `move` event — followed by the record event
`draw_claim_failed { rule, claimer, intended_move, reason, penalty }`
inside the **same operation envelope** (§7.3: consecutive `server_seq`
values, one fsync/commit, one ack); the opponent receives **+2 minutes**.
Exactly one move is applied: `pos_version` +1 exactly once, `game_version`
+1 (ledger insertion), `server_seq` +2. The ack reports the post-envelope
versions (`applied_server_seq` = the `draw_claim_failed` seq; the `move`
event is the immediately preceding seq) plus the failure `reason`. The
move is never applied twice, and the envelope guarantees the claim outcome
can never be replayed without its move or vice versa (§7.3 crash table).

**Time penalty (§9.5.3) — persistent ledger, applied exactly once:**
outcomes C and D owe the opponent **+120 s**. Storing `penalty_secs: 120`
alone does **not** satisfy this; the penalty is a durable ledger entry with
a defined application protocol:

- **Persisted instruction.** Every `draw_claim_failed` event (C and D)
  carries the full penalty instruction, not just an amount:
  `penalty: { penalty_id, beneficiary_color, beneficiary_user_id,
  amount_secs: 120, basis_server_seq, clock_application }` in the event
  body. `penalty_id` is the claim operation's `op_id` (§7.3) — stable
  across crash/recovery because the envelope that created it is the
  durable record. `basis_server_seq` is this event's own `server_seq`.
  A game's time control (including "unlimited/no clock") is fixed at
  creation; clock-*module* enablement is a deployment property that can
  differ between sessions of the same game.
- **Ledger (derived, rebuildable).** Per game, replaying the log folds
  each `draw_claim_failed` into a ledger entry keyed by `penalty_id`:
  `{ beneficiary, amount_secs, basis_server_seq, state }`, where `state`
  ∈ `pending | applied | waived_no_clock`. The ledger is rebuilt by the
  same replay that rebuilds position/`GameHistory` (§7.4) — it is never
  stored only in memory — and snapshots carry it (§5.3), so a pending
  penalty survives restart, replay, snapshot load, and reconnect.
- **Clocks live at claim time.** `clock_application: applied_at_persist`
  is recorded in the event; applying is part of the claim operation's
  in-memory fold (opponent's remaining += 120 s, ledger entry → `applied`)
  after the envelope is fsync'd/committed and before the ack (§7.3).
  Replay of an `applied_at_persist` entry reproduces the same fold
  exactly once (each persisted event folds once, in `server_seq` order),
  so recovery cannot add the 120 s a second time.
- **Clocks not (yet) implemented/enabled.** `clock_application: deferred`
  is recorded and the entry stays `pending`: no remaining time is touched
  (a game whose clock module is off is treated as not ticking for this
  purpose). On the first session load/replay after clocks become
  available — before any new command is accepted and before any snapshot
  reflecting the game is sent — the session appends, per pending entry in
  `basis_server_seq` order, a persisted `clock_penalty_applied {
  penalty_id, beneficiary_color, amount_secs: 120 }` event (own envelope,
  own `server_seq` +1, `game_version` +1, `pos_version` unchanged) and
  folds it: entry → `applied`, remaining += 120 s on the §6 recovery
  basis (`remaining_at_last_event` incl. the clamped offline delta).
  Restart/replay then sees `pending → applied` in the log and never
  re-applies; a duplicate `clock_penalty_applied` for an already-applied
  `penalty_id` is a fold no-op (the fold transitions `pending → applied`
  only), so application is **exactly once** under any number of
  restarts/replays. Clients observe catch-up through the same event
  stream/snapshot — never through a silently changed clock.
- **No-clock games (documented MVP deviation).** If the game's time
  control is unlimited/no-clock, there is no remaining time to augment:
  the entry is recorded with `state: waived_no_clock` (still auditable in
  the log, never pending forever, never caught up later). A whole game
  played with clocks disabled is therefore a **documented MVP deviation
  from full FIDE §9.5.3 clock-penalty behaviour** — the opponent's remedy
  in that mode is the continuation/move outcome only. The deferred path
  above exists for the narrower case "timed game, clock module not yet
  live"; P3 ships clocks with claims (roadmap P3), so deferral is a
  contingency, not the expected path. The ack for C/D reports the
  penalty instruction (`penalty_id`, `amount_secs`, and
  applied-vs-pending-vs-waived state) so no path is a silent omission.

**Staleness/status interactions:** claims carry `expected_pos` and pass the
§5.4 staleness check; a claim arriving after a terminal condition already
arose fails the Active status check (e.g. mate was delivered first — mate
wins); a granted claim ends the game before any further precedence
evaluation.

**Reconnect:** outcomes A–D all flow through the event log with normal
`server_seq` assignment inside operation envelopes (§7.3);
`hello.last_seq` deltas reproduce them exactly — a client reconnecting
after outcome D replays the `move` event followed by the
`draw_claim_failed` record event (consecutive seqs, same envelope), and a
snapshot taken after recovery reports the same post-operation
`pos_version`/`game_version` and penalty-ledger state as live replay
(§7.4).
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
  since last_event, clamped by config max_offline_recharge)` — a reconnected
  player never gains more than the configured cap. Exact clamp value is a
  gameplay/config decision recorded in review-notes.md.
- **Draw-claim penalties (§9.5.3):** incorrect-claim +120 s penalties are
  not a clock-module side effect; they are durable ledger entries folded
  from `draw_claim_failed` events (§5.7 "Time penalty"). Live application,
  deferred catch-up via persisted `clock_penalty_applied` events, and the
  no-clock MVP deviation are defined there; clock recovery (§7.4) rebuilds
  the ledger from the log and runs catch-up before accepting commands, so
  a penalty is applied exactly once across restart/replay/reconnect.

---

## 7. Persistence, durability, and recovery

### 7.1 What is written

Per game, an **append-only event log** is the single source of truth:

```text
events.jsonl     — one JSON operation envelope per line (§7.3):
                   {op_id, cmd_id?, game_id, base_server_seq,
                    events: [{seq, type, body, wall_ts}, ...]}
                   (≥1 events, consecutive seqs; single-event operations
                    are envelopes of length 1)
record.json      — written once on terminal state (finished/aborted)
_meta/format     — layout version + provider id
```

Snapshots for fast load are a *cache* of the log (rebuildable); the log is
authoritative in both file and PostgreSQL providers (PG: `game_events`
table, `(game_id, seq)` unique, one row per event, all rows of an operation
sharing its `op_id` and inserted in one transaction — §7.3).

### 7.2 Durability guarantee (exact wording)

**An operation envelope is fsync'd to storage (file) / committed (PG)
before its `ack` is sent and before any of its events are broadcast.**
Therefore: ack received ⇒ the whole operation durable (all its events,
their version effects, and any penalty-ledger entry) ⇒ present after any
crash. Broadcast ordering is *after* persistence, never before — so a crash
between persist and broadcast loses nothing durable; on recovery the
operation is replayed from the log to waiting/reconnecting clients via
their `server_seq` watermark. A single fsync is a *durability* boundary for
the envelope's bytes, not by itself an atomicity mechanism: all-or-nothing
*visibility* of a multi-event operation comes from the framing/transaction
rule in §7.3, not from fsync alone.

- Cost accepted: one fsync per operation (per move/claim). Chess games are
  move-sparse (seconds between moves); cheap at MVP scale. Batched/async
  fsync is a future optimization with a *weaker* guarantee and would be an
  explicit documented downgrade.
- **Partially written operation (torn tail):** JSONL with `\n` terminators,
  one envelope per line — a crash mid-write leaves a truncated,
  unterminated last line. Recovery: parse lines, stop at the first line
  that fails to parse or lacks a terminator, truncate the file there
  (logged). Since fsync precedes ack, no *acked* operation can sit in a
  torn tail; an unacked torn envelope is discarded *whole* (§7.3).

### 7.3 Atomicity of a transition — operation envelopes (validate → persist → memory → broadcast)

Multi-event operations (outcome D: `move` + `draw_claim_failed`) must be
all-or-nothing: replay must never expose the move without the claim outcome
and its penalty, nor the penalty without the move. The mechanism is an
**operation envelope** — the unit of persistence is one server-side
operation, not one event:

```text
OperationEnvelope = {
  op_id: uuid,                 // server-generated; also the penalty_id of
                               // any draw_claim_failed it contains (§5.7)
  cmd_id: uuid?,               // client command that caused it, if any
  game_id,
  base_server_seq,             // seq before this operation (0 if none)
  base_pos_version, base_game_version,
  events: [ {seq, type, body, wall_ts}, ... ]   // consecutive seqs,
                               // base_server_seq+1 .. in order
}
```

- Normalization: **every** command's persisted effects are one envelope
  (length 1 for a plain move/outcome A/outcome C; length 2 for outcome D).
  `server_seq` values are allocated inside the envelope under the session
  task's serialization, before the write, so a committed operation's seqs
  are always consecutive and gapless.
- **File provider:** the envelope is appended as **one JSONL line**
  (single framed write, `\n`-terminated) then fsync'd. All-or-nothing
  visibility comes from the framing rule (§7.2 torn tail): a line that is
  unterminated or fails to parse is truncated whole on recovery — partial
  bytes from an interrupted write are never replayed as a partial
  operation. (A fully-written line whose fsync was still pending at power
  loss may simply be absent after recovery; that is indistinguishable from
  "never persisted" and safe, because no ack was sent before fsync
  returned.)
- **PG provider:** `append_operation(envelope)` inserts all event rows
  (sharing `op_id`) in **one transaction** under the unique
  `(game_id, seq)` constraint. Uncommitted ⇒ zero rows visible; commit ⇒
  all rows visible. A duplicate-key violation on retry means the operation
  was already persisted (idempotent append, keyed by `op_id`/`seq`).
- Validation and the memory update happen **inside the single
  `GameSession` task** — one owner, no lock contention: the session
  validates a command, builds the envelope, awaits
  `append_operation(...)` (fsync'd/committed), then folds the envelope
  into in-memory state (position, `GameHistory`, versions, penalty
  ledger, clocks), then broadcasts its events flattened in `server_seq`
  order, then sends the ack. A crash after persist but before the memory
  update is fine: recovery replays the log from scratch (§7.4). If
  persistence *fails* (disk error) the command is rejected with
  `error(persistence)` — nothing is durable (torn line / rolled-back tx)
  and in-memory state is untouched; the client may retry.
- Per-game writer serialization: **one file-writer mutex per game** (not
  global) — games are independent; per-game serialization keeps unrelated
  games from queueing behind each other. The ordering that matters is
  per-`server_seq`, guaranteed by the session task itself.
- File-write classes (file provider): **event-log appends** (one envelope
  line each) hold the per-game writer lock;
  **record/snapshot/metadata replacement** (`record.json`, snapshot cache,
  user/session files) uses atomic temp → `fsync`(file) → `rename` →
  **`fsync`(parent dir)** (POSIX; the Windows equivalent and its caveats
  are documented in ADR-0005 §2 — rename visibility is atomic on both
  platforms, explicit directory-entry durability is POSIX-only) and needs
  **no** game-log lock — rename is atomic, so an independent game and a
  metadata write never block each other.

**Outcome-D crash recovery (the four boundaries).** Both events belong to
one operation; recovery is defined at every crash point:

| Crash point | Log after recovery | Authoritative state after replay | Ack | Recovery behaviour |
|---|---|---|---|---|
| 1. Before either event persisted | No envelope (a torn partial line, if any, is truncated whole) | Neither event: position/history/versions/ledger exactly as before the claim; claim unprocessed | Never sent (ack is post-persist) | Truncate torn tail; session rebuilds pre-claim state. Client reconnects, receives no delta for the claim, and may resubmit (revalidated from current state; still the claimer's turn, since no move was applied) |
| 2. After the first event's bytes written, before the second / before write completes | **No visible partial operation**: file = unterminated/unparseable line → truncated whole; PG = uncommitted tx → rolled back, zero rows | Identical to case 1 — replay can never expose `move` without `draw_claim_failed` | Never sent | As case 1. (Interim bytes may exist on disk physically; they are not a valid envelope and are never folded.) |
| 3. After both events written (fsync'd/committed), before ack | Complete valid envelope present | Both events folded: move applied (`pos_version` +1), failure recorded (`game_version` +1), penalty ledger entry inserted (applied if clocks live, else pending — §5.7) | Possibly never sent, or sent but lost | Replay includes the envelope; reconnect delta (`hello.last_seq`, §5.3) delivers `move` then `draw_claim_failed`. Ack loss does not lose the outcome — the envelope is the source of truth, the ack is only a notification. A resubmitted duplicate cannot re-apply (turn/stale checks, §5.5/§7.5) |
| 4. After ack | Complete valid envelope present (ack is sent only post-persist) | Identical to case 3 | Sent (may or may not have been received) | Identical to case 3; clients that already applied the events discard replayed copies by `server_seq <= last_applied` (§5.5) |

The same envelope rule covers single-event outcomes (A, C, plain moves):
their crash semantics are cases 1/3/4 with a length-1 envelope, and case 2
cannot tear a *visible* half-operation. Existing ordering/reconnect
guarantees are unchanged and strengthened: deltas flatten envelopes in
`server_seq` order, snapshot `as_of_server_seq` lands only on envelope
boundaries (§5.3), and a reconnect after outcome D always reproduces
`move` + `draw_claim_failed` together or neither.

### 7.4 Crash recovery sequence

1. Boot: load `_meta/format`; scan games with non-terminal state.
2. Per unfinished game: replay `events.jsonl` envelope-by-envelope into a
   fresh session (truncate torn tail first — whole envelopes only, §7.3);
   validate per envelope: `op_id` unseen for this game, event seqs are
   consecutive from `base_server_seq + 1`, and version effects fold
   consistently (`pos_version` advances once per `move` event,
   `game_version` once per §5.2 transition) — any inconsistency fails the
   load loudly (logged corruption), never a silent partial fold. Rebuild
   position **and** `GameHistory` (Zobrist hashes over the normalized
   `RepetitionKey`, §5.7 — rebuilt by replaying, not stored separately)
   **and** the clock-penalty ledger (§5.7: `pending | applied |
   waived_no_clock` per `penalty_id`; `applied_at_persist` entries fold
   into the clock basis at their own seq during replay, so the restored
   `remaining_at_last_event` already includes them exactly once); restore
   clocks with the §6 clamped wall-clock delta. If clocks are now available and ledger entries are
   `pending`, run deferred catch-up (§5.7: persisted
   `clock_penalty_applied` envelopes) before accepting commands.
3. Sessions load **lazily** (on reconnect/relevance), not all at boot,
   bounded by config.
4. Clients reconnect with `hello.last_seq`; the delta/snapshot rule (§5.3)
   delivers exactly what they missed — this is the recovery path for a
   crash between persistence and broadcast. The delivered state (delta
   events, or snapshot at an envelope boundary with
   `pos_version`/`game_version`/ledger) is identical to live folding of
   the same log.

### 7.5 Duplicate commands after restart

The idempotency cache is **in-memory per session** and not persisted in
MVP. (Envelopes record `op_id`/`cmd_id` for recovery validation and
penalty identity, §7.3, but MVP recovery does not use them to replay
success acks.) After a restart, a replayed `cmd_id` misses the cache and
hits the semantic checks (§5.5): rejected as stale/out-of-turn rather than
applied twice — including a resubmitted outcome-D claim whose envelope
already persisted (case 3/4, §7.3): the move is in the replayed state, so
turn/stale checks reject re-execution and the claim outcome is not lost.
Accepted guarantee: at-most-once application holds; replayed-success-ack
only holds within a session's lifetime. Persisting ack'd `cmd_id`s is a
later refinement if telemetry shows it matters.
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
errors carry `game_id` + `server_seq` context for logs.

Note: claim failure reasons split per outcome (§5.7) — `not_to_move`,
`illegal_intended_move` arrive as **outcome B** (error ack, no events);
`no_repetition` / `halfmove_below_threshold` arrive inside a successfully
processed command whose envelope events are outcomes **C** or **D**; the
ack then reports the failure reason plus the post-envelope
`applied_server_seq`/`applied_pos_version`/`applied_game_version` (B is
the only outcome with no `applied_*` fields, having appended nothing).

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
| Unit (chess-core) | perft (startpos d1–5, Kiwipete d1–4 — exact FEN + values in roadmap P1); castling, en passant, promotion; threefold/fivefold via `GameHistory`; **repetition identity (`RepetitionKey`, §5.7): castling-availability difference breaks repetition (incl. rook shuttle-out-and-back losing rights), castling rights present-but-not-playable-this-turn do not; en-passant FEN square with no capturable pawn ⇒ ignored, legally available en-passant capture ⇒ distinguishes, pseudo-legal but illegal en-passant capture (pinned pawn / discovered check) ⇒ ignored; side-to-move difference distinguishes; halfmove/fullmove-only difference does not**; 50/75-move incl. **mate-takes-precedence**; FIDE 5.2.2 dead positions (K+N+N v K **not** auto-drawn); draw-claim detection (§5.7): current-position and intended-move modes on a history copy, illegal-move detection, board invariance on evaluation; SAN/PGN round-trips |
| Unit (game-server) | command pipeline matrix (seat/status/turn/stale/dup/evicted-dup); `server_seq` assignment (gapless, +1 per persisted event incl. record/`clock_penalty_applied` events); `pos_version`/`game_version` effects per §5.2; snapshot-vs-delta decision (snapshot lands on envelope boundaries, carries all three versions + penalty ledger); clock expiry + recovery clamp; idempotency cache; **draw-claim outcomes A–D (§5.7): A (both modes) emits no `move` event, board/history/`pos_version` unchanged, `game_version` +1; B appends nothing (all versions unchanged); C appends only `draw_claim_failed`, `pos_version` unchanged, `game_version` +1, +120 s penalty applied/pending per ledger; D applies exactly one move (`pos_version` +1 exactly once) + `draw_claim_failed` in one envelope (`server_seq` +2 consecutive), +120 s penalty**; **clock-penalty ledger: deferred entries survive restart/replay/snapshot, catch-up on clock enablement applies exactly once (re-restart does not re-apply), duplicate `clock_penalty_applied` is a no-op, no-clock games record `waived_no_clock`**; **operation-envelope crash tests (§7.3, all four boundaries: before persist / mid-envelope torn-or-uncommitted / after both-before-ack / after ack ⇒ both-events-or-neither, ack-loss does not lose outcome D)** |
| Integration (in-proc axum) | upgrade auth: cookie ok, ticket ok, ticket replay ⇒ 401, expired ticket ⇒ 401; hello/welcome; reconnect replaces connection; ping/pong; protocol error mapping; **claim-outcome replay across reconnect (delta reproduces the identical event flow; snapshot and delta paths agree on `pos_version`/`game_version`/penalty state after recovery); deferred-penalty catch-up events delivered in-band on reconnect after clock enablement** |
| E2E (two real WS clients, tokio-tungstenite dev-dep) | full game to checkmate; drop/reconnect mid-game with delta sync; drop + server restart with snapshot resync; duplicate cmd_id after ack loss; server restart after outcome D (and after a crash at each §7.3 boundary) ⇒ reconnect snapshot/delta consistent with live state |
| **Browser E2E (MVP phase P4)** | Dioxus web client + server host: two browser contexts play a complete game online; reconnect after refresh — **belongs to the playable-MVP milestone, not post-MVP** |