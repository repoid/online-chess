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
| `game_version` | server | **per game**, monotonic from 0 | **Non-position game-state version** (new in round 6, counting rule fixed in round 7): increments by **exactly 1 per committed logical operation** (operation envelope, §7.3) **iff that operation's fold changes any non-position state** — status (`start` Waiting→Active; terminal transitions: `draw_claimed`, `resign`, `draw_result`, `timeout`, abort, a game-ending move), draw-offer state, or clock-penalty ledger (`draw_claim_failed` insertion, deferred `clock_penalty_applied`, §5.7). It is **at most +1 per envelope however many non-position transitions the envelope folds** (e.g. outcome D whose move also ends the game: terminal transition + ledger insertion in one envelope ⇒ +1 total, not +2). Pure position moves that do not end the game do not increment it. Creation (Waiting, no persisted event yet) sets it to 0; the `start` operation increments it to 1. Carried in snapshots/acks so clients can observe status/penalty-ledger changes; it is **not** a staleness gate (see below) |
| `ack` | server | per command | `{ cmd_id, ok \| error, applied_server_seq?, applied_pos_version?, applied_game_version?, current_server_seq?, current_pos_version?, current_game_version? }` — echoed `cmd_id`, so the client correlates without counting. A command that persisted an operation envelope carries `applied_*` = the versions **after** that envelope (§7.3). A command that persisted **nothing** (outcome B, §5.7; stale/illegal/turn rejections) carries **no `applied_*`** and instead `current_*` = the game's **current, unchanged** synchronization triple at rejection time (§5.5) |

**Three versions, distinct roles.** `server_seq` orders *every* persisted
event and is the resync/watermark anchor (`hello.last_seq`, deltas,
snapshots). `pos_version` counts *applied moves only*. `game_version`
counts *committed operations that changed non-position state only* (status changes and
penalty-ledger changes; at most +1 per operation). Consequences: a clock tick, presence change,
draw-offer event, `draw_claim_failed` record event, or terminal status
change advancing `server_seq` (and possibly `game_version`) must **never**
make a client's pending `move` stale — move/draw-claim staleness is judged
solely by `expected_pos` vs `pos_version`. `hello`, deltas, and acks still
track `server_seq`; snapshots carry all three versions. Per-outcome
`pos_version`/`game_version`/`server_seq` effects for draw claims are
tabulated in §5.7.

**Version increments per operation (round 7 — normative).** `server_seq`
advances **+1 per persisted event**, including every event inside a
multi-event envelope. `pos_version` advances **+1 iff a move is applied**
(at most one move per envelope in this protocol). `game_version` advances
**+1 per committed logical operation iff its fold changes any
non-position state, at most +1 per envelope** however many non-position
transitions that envelope folds. Initial values at creation (Waiting, no
`start` yet): `server_seq` 0, `pos_version` 0, `game_version` 0.

| Operation | Persisted events (one envelope) | `server_seq` | `pos_version` | `game_version` |
|---|---|---|---|---|
| Creation (`Waiting`, before `start`) | none yet | 0 | 0 | 0 |
| `start` (Waiting→Active) | `start` ×1 | +1 | 0 | +1 |
| Normal move, game continues | `move` ×1 | +1 | +1 | 0 |
| Game-ending move (mate / stalemate / dead position / auto-draw on the move) | `move` ×1 carrying the result | +1 | +1 | +1 |
| Draw claim A — granted (current-position **or** intended-move mode) | terminal `draw_claimed` ×1, **no `move`** | +1 | 0 | +1 |
| Draw claim B — inadmissible (illegal/malformed intended move, wrong player) | **none** (error ack only, §5.5) | 0 | 0 | 0 |
| Draw claim C — failed current-position claim | `draw_claim_failed` ×1 (penalty instruction, §5.7) | +1 | 0 | +1 |
| Draw claim D — failed intended-move claim, legal move | `move` + `draw_claim_failed` (consecutive seqs) | +2 | +1 | +1 (one per operation — even if the move also ends the game) |
| Resignation | terminal `resign` ×1 | +1 | 0 | +1 |
| Timeout (flag fall) | terminal `timeout` ×1 | +1 | 0 | +1 |
| Clock penalty, clocks live (`applied_at_persist`) | none extra — ledger born `applied` inside the C/D envelope | (counted there) | 0 | (counted there) |
| Clock penalty, deferred catch-up | `clock_penalty_applied` ×1 per pending entry, own envelope | +1 each | 0 | +1 each |
| Clock penalty, no-clock game (`waived_no_clock`) | none extra — ledger born waived inside the C/D envelope | (counted there) | 0 | (counted there) |
| Draw offer / acceptance | `draw_offer` ×1 / terminal `draw_result` ×1 | +1 | 0 | +1 |
| Other terminal transitions (abort, agreed draw) | terminal event ×1 | +1 | 0 | +1 |
| Other clock changes (tick, display, pause/resume, §6) | **none — ephemeral, unpersisted** | 0 | 0 | 0 |

The only persisted clock-related facts are the `clock_penalty_applied`
catch-up event, the penalty instruction inside `draw_claim_failed`, and
the terminal `timeout` event; everything else about clocks is recomputed
from the last persisted basis (§6). A snapshot's triple is the **current**
triple at its `as_of_server_seq` envelope boundary — the same values a
non-persisting error ack reports as `current_*` (§5.5).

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
        cmd.expected_pos != pos_version → error(stale, {current triple})
        (compared against the POSITION version only — never `server_seq`,
         never `game_version`; clock/presence/penalty/status events never
         make a move or claim stale; the move is NOT auto-replayed; the
         error ack carries the current triple, §5.5, and persists nothing)
  → legality check via chess-core (authoritative)
  → draw_claim kinds: claim validation (§5.7) — simulated on a copy of
       position/history; authoritative state mutates only per the outcome
       (A/B/C: never; D: the intended move is played)
   → PERSIST operation envelope (fsync/commit — §7.3): assign consecutive
        `server_seq` values inside the envelope; a move-bearing event bumps
        `pos_version` once per applied move; the envelope bumps
        `game_version` by 1 iff its fold changes any non-position state
        (§5.2 increment table, §5.7 outcome table)
  → in-memory state update by folding the envelope (session)
  → broadcast the envelope's events to sink; store ack; send ack
    (with applied_server_seq / applied_pos_version / applied_game_version)
    to the command's connection
```

**Acknowledgements:** every `cmd` gets exactly one `ack` (or a protocol
error). A persisted operation's ack carries `applied_server_seq` +
`applied_pos_version` + `applied_game_version` (post-envelope) so the client
can fold the ack into its event watermark **and** confirm/refresh its
optimistic-move position version and status/penalty-ledger version. For
multi-event operations (outcome D) the `applied_*` fields report the
versions **after the whole envelope**; `applied_server_seq` is the
envelope's last event's `server_seq`. A command that persists nothing
(outcome B, stale/illegal/turn rejections) instead carries `current_*` —
the game's current, unchanged triple (§5.5) — and no `applied_*`; no event
is ever created merely to acknowledge an inadmissible request.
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
  success ack. **Exception (round 7):** `draw_claim` command ids are
  **retained in the cache until the session unloads** (claims per game are
  few; a failed current-position claim's semantic checks alone would not
  stop a same-`cmd_id` retry from minting a second penalty — §5.7), so a
  replayed claim command is always answered from the cache and can never
  create a second penalty. Recovery additionally rebuilds the applied
  `cmd_id` index from the envelopes themselves (§7.5).
- **Duplicate events on the client:** client discards any event with
  `server_seq <= last_applied` (network replay, resync overlap).
- **Stale command:** `expected_pos` ≠ current `pos_version` ⇒
  `error(stale, {current_server_seq, current_pos_version,
  current_game_version})` (no `applied_*`, nothing persisted); the client
  rolls back its optimistic move, applies what it missed (delta by
  `server_seq` from its watermark, else snapshot), and the player may
  replay — no server-side auto-replay. An unrelated event that advanced
  `server_seq` and/or `game_version` but not `pos_version` (clock tick,
  presence, `draw_claim_failed`, terminal status) never triggers this.
- **Rejected vs. stale — reading a non-persisting error ack (round 7).**
  Every rejection-without-persistence ack (`stale`, `not_to_move`,
  `illegal_intended_move`, `illegal_move`, `not_your_turn`, …) carries the
  **current triple** `{current_server_seq, current_pos_version,
  current_game_version}` — the authoritative values at rejection time,
  identical to what a snapshot taken at that moment would carry, and
  **never incremented values**. The client distinguishes the cases by
  `error` code, then uses the triple to decide whether resync is needed:
  - `error == stale`: the command's `expected_pos` did not match
    `current_pos_version` — the client's position view is behind. Roll
    back any optimistic move, then resync by `server_seq` (§5.3).
  - any other rejection (outcome **B** included): the command was
    *inadmissible*, not stale — for outcome B, `expected_pos` matched
    `current_pos_version` (the claim was judged against the current
    position) yet the claim itself was refused. If the ack's triple equals
    the client's last-applied triple, the client is already in sync:
    discard the rejected intent (a claim's intended move is never applied
    optimistically, so nothing to roll back for B) and continue — **no
    snapshot, no hello round-trip needed**.
  - If the triple is *ahead* of the client's watermark (`current_server_seq`
    > last applied), the client missed events while composing the command:
    resync via `hello { last_seq: <its watermark> }` delta (§5.3) — a full
    snapshot only when `last_seq` is absent/0/ahead-of-server or the
    retention window no longer covers `last_seq + 1`. The server never
    forces a snapshot merely because a command was rejected.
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
= applied-move count; `game_version` = +1 per operation that changed
non-position state; `server_seq` advances once per persisted event):

| Outcome | Condition | Events appended (one operation envelope, §7.3) | Position change | `server_seq` | `pos_version` | `game_version` |
|---|---|---|---|---|---|---|
| **A. Granted** (§9.5.2) | threshold met — current **or** intended-move mode | single terminal `draw_claimed { rule, claimer, intended_move? }` — **no `move` event** | **No** — intended move is never played | +1 | **Unchanged** | +1 (Active→Finished) |
| **B. Inadmissible** | illegal/malformed intended move, or wrong player (`not_to_move`) | **none** (error ack carrying the current triple, §5.5) | No | unchanged (no persisted event) | **Unchanged** | unchanged |
| **C. Failed current-position claim** (§9.5.3) | threshold not met on the current position | record event `draw_claim_failed { rule, claimer, reason, penalty }` | No (no move made) | +1 | **Unchanged** | +1 (penalty-ledger insertion) |
| **D. Failed intended-move claim, legal move** (§9.5.3) | intended move legal, threshold not met | `move` event, then record `draw_claim_failed { rule, claimer, intended_move, reason, penalty }` — consecutive `server_seq` values inside one envelope | **Yes — exactly one move** | +2 (one per event) | **+1 exactly once** (the move) | +1 (one per operation — the ledger insertion; still +1 total even if the move also ends the game) |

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
`server_seq`, `pos_version`, and `game_version` all unchanged. The ack
carries **no `applied_*` fields** (nothing was applied) and instead the
**current triple** — the authoritative synchronization values at rejection
time, not incremented values. Example (values illustrative):

```json
{ "type": "ack", "body": { "cmd_id": "…", "ok": false,
  "error": "not_to_move",
  "current_server_seq": 42, "current_pos_version": 17,
  "current_game_version": 3 } }
```

The client distinguishes this from `error(stale, …)` purely by `error`
code (§5.5): for outcome B the position precondition matched — the claim
was judged and refused on admissibility — so if the triple equals the
client's last-applied values it is already in sync and needs neither
rollback (a claim's intended move is never applied optimistically) nor a
snapshot; if `current_server_seq` is ahead of its watermark it resyncs by
delta (§5.5). No persisted event is created merely to acknowledge an
inadmissible request. *Compliance note:* FIDE §9.5.3 governs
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
  ∈ `pending | applied | waived_no_clock`. The state an entry is **born**
  in is read from the event's `clock_application`: `applied_at_persist`
  ⇒ born `applied`; `deferred` ⇒ born `pending` (the only state that can
  later transition, via `clock_penalty_applied`: `pending → applied`);
  `waived_no_clock` ⇒ born waived (terminal, never transitions). The
  ledger is rebuilt by the
  same replay that rebuilds position/`GameHistory` (§7.4) — it is never
  stored only in memory — and snapshots carry it (§5.3), so a pending
  penalty survives restart, replay, snapshot load, and reconnect.
- **Clocks live at claim time.** `clock_application: applied_at_persist`
  is recorded in the event; the ordering is strict — envelope fsync'd/
  committed **first**, then the claim operation's in-memory fold applies
  it (opponent's remaining += 120 s, ledger entry born `applied`) before
  the ack (§7.3). The clock adjustment is therefore never effective
  before its instruction is durable: a crash between fsync and fold is
  recovered by replay folding `applied_at_persist` at that seq into the
  restored basis **exactly once** (each persisted event folds once, in
  `server_seq` order), and a crash before fsync loses the whole envelope
  (nothing acked, claim re-submittable — §7.3 table). No separate
  `clock_penalty_applied` event exists on this path; the originating
  event *is* the transition record.
- **Clocks not (yet) implemented/enabled — deferred catch-up.**
  `clock_application: deferred` is recorded and the entry is born
  `pending`: no remaining time is touched (a game whose clock module is
  off is treated as not ticking for this purpose). Catch-up is a
  recovery/load procedure, in this exact order: (1) on the first session
  load/replay after clocks become available — before any new command is
  accepted and before any snapshot reflecting the game is sent — the
  session takes the `pending` entries in `basis_server_seq` order;
  (2) per entry it appends a persisted `clock_penalty_applied {
  penalty_id, beneficiary_color, amount_secs: 120 }` event (own envelope,
  own `server_seq` +1, `game_version` +1 per §5.2, `pos_version`
  unchanged); (3) only after that envelope is fsync'd/committed does the
  fold apply it (entry `pending → applied`, remaining += 120 s on the §6
  recovery basis incl. the clamped offline delta). Crash windows are
  safe by construction: crash before the catch-up envelope is durable
  ⇒ incomplete/uncommitted, class-A-truncated/rolled back, entry still
  `pending`;
  crash after durable but before fold ⇒ replay folds it exactly once;
  crash mid-catch-up (some entries appended, rest pending) ⇒ the next
  load resumes catch-up for the remaining `pending` entries only.
  Restart/replay then sees `pending → applied` in the log and never
  re-applies; a duplicate `clock_penalty_applied` for an already-applied
  `penalty_id` is a fold no-op (the fold transitions `pending → applied`
  only), so application is **exactly once** under any number of
  restarts/replays. Clients observe catch-up through the same event
  stream/snapshot — never through a silently changed clock.
- **Retries & duplicates — never lost, never twice.** `penalty_id` is the
  originating operation's `op_id`, persisted inside the same envelope as
  the instruction, so the instruction cannot exist without its identity
  or vice versa. A duplicated command can never mint a second penalty:
  in-session, the cached ack is replayed and `draw_claim` `cmd_id`s are
  never eviction candidates (§5.5); after restart, the applied-`cmd_id`
  index rebuilt from the envelopes rejects the retry as `error(dup)`
  (§7.5). The fold-side guard (transition out of `pending` only; born
  states above) makes double application impossible even if a stray
  duplicate event were ever replayed.
- **No-clock games (documented MVP deviation).** If the game's time
  control is unlimited/no-clock, there is no remaining time to augment:
  the entry is born `waived_no_clock` in the originating fold (recorded
  in the log, auditable, never `pending`, never caught up later — a
  game's time control is fixed at creation, so a waived entry can never
  become applicable). A whole game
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
- **Persisted vs. ephemeral clock changes (round 7):** the only persisted
  clock facts are the terminal `timeout` event, the penalty instruction
  inside `draw_claim_failed`, and the deferred-catch-up
  `clock_penalty_applied` event (§5.7). Ticks, display values, and
  pause/resume are ephemeral session computations from the last persisted
  basis (`remaining_at_last_event` + elapsed/ clamped delta) — they
  persist nothing and advance no version (§5.2 table).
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
events.jsonl     — one framed operation-envelope record per line (§7.3):
                   "<len>:<crc32>\t<json>\n" where <json> is the compact
                   OperationEnvelope {op_id, cmd_id?, game_id,
                   base_server_seq, base_pos_version, base_game_version,
                   events: [{seq, type, body, wall_ts}, ...]} (≥1 events,
                   consecutive seqs; single-event operations are envelopes
                   of length 1), <len> its byte length, <crc32> the CRC-32
                   of those bytes — both are verified before a record is
                   ever folded (§7.3 recovery scan)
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
- **Acknowledgement boundary (file provider).** An operation is
  **acknowledged** when its framed record has been fully written (`write_all`
  returned) **and** the file `fsync` has returned successfully. The `ack` is
  sent only after this point. The log itself is the durability record —
  there is no separate commit metadata file. A complete, valid, chain-consistent
  framed record in the log **is** the evidence that the operation was
  acknowledged.
- **Incomplete trailing envelope (round 9 — conservative recovery).** A crash
  mid-write can leave an incomplete final record: EOF before the complete
  `<len>:<crc32>\t` prefix, before the declared payload length, or before
  the terminating `\n`. Such a tail is **automatically truncated only when
  independent evidence from the log itself proves the operation was never
  acknowledged**. Independent evidence means: (a) the preceding record is
  complete and valid; (b) the incomplete tail begins immediately after that
  record's `\n` terminator (no gap); (c) the tail's header prefix (the
  `<len>:<crc32>\t` bytes that are present) declares a `base_server_seq`
  equal to the last valid folded `server_seq` (i.e., it is the expected next
  operation). If any of these conditions cannot be verified — including when
  the tail is too short to read even the length prefix — the log is
  **preserved byte-for-byte and the game is quarantined** for operator
  recovery (§7.3 decision table, class A-ambiguous). A **complete** record
  that fails CRC/length/parse, and any chain/semantic inconsistency, are
  **corruption, not torn writes** — recovery fails, the log is preserved
  byte-for-byte, and acknowledged history is never silently discarded
  (§7.3 decision table + corruption-preservation procedure).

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
- **File provider — framing (round 7: length *and* checksum).** Each
  envelope is appended as **one framed record** under the per-game writer
  mutex: `<len>:<crc32>\t<json>\n` — `<json>` is the compact-serialized
  `OperationEnvelope` (UTF-8; JSON string escaping guarantees no raw
  `\n` inside the payload), `<len>` is its exact byte length in decimal,
  `<crc32>` is the CRC-32 (IEEE) of the payload bytes as 8 lowercase hex
  digits. The writer emits the whole record in one `write_all`, then
  `fsync`s the file (and the parent directory when the file was just
  created); the ack is sent only after that `fsync` returns. **fsync is
  a durability boundary, not atomic visibility** — all-or-nothing
  recovery comes from the framing + chain validation below, never from
  assuming one write/fsync is atomic. (A fully-written record whose
  fsync was still pending at power loss may simply be absent after
  recovery; that is indistinguishable from "never persisted" and safe,
  because no ack was sent before fsync returned.)
- **File recovery — read-only validation scan, four failure classes
   (round 9).** Recovery opens the log **read-only** and scans from offset 0,
   record by record, folding into throwaway in-memory state; the file is not
   mutated during validation, and no writer exists yet. A record is
   **foldable iff all** of: (a) it is `\n`-terminated; (b) the header parses
   (`<len>` decimal, `<crc32>` 8 hex digits, `\t` separator) and `<len>`
   equals the payload byte count; (c) the CRC-32 matches the payload bytes;
   (d) the payload parses as a structurally valid `OperationEnvelope`;
   (e) the chain check passes against the state folded so far — event seqs
   consecutive from `base_server_seq + 1`, `base_pos_version`/
   `base_game_version` equal the folded versions, `op_id` not seen before
   for this game (or identical-payload duplicate per `append_operation`),
   and the envelope's version effects fold consistently (§7.4). Replay folds
   whole envelopes only, so outcome D can never be recovered as
   `move`-without-`draw_claim_failed`. The first failing record is classified
   exactly once (round 9 decision table):

   | Class | Condition (first failing record) | Examples | Recovery action | File mutation |
   |---|---|---|---|---|
   | **A. Incomplete trailing envelope — verifiable** | EOF reached before record complete (before complete `<len>:<crc32>\t` prefix, before declared payload length, or before terminating `\n`); **all preceding records valid**; tail starts immediately after last valid record's `\n`; tail's readable header prefix declares `base_server_seq` = last valid folded `server_seq` (expected next operation) | Interrupted `write_all`; power loss mid-append of a new operation | Truncate to the incomplete record's start offset, `fsync` the file, then resume the writer there (§7.3 writer resume) | Controlled truncation of the unacked tail only, after validation |
   | **A-ambiguous. Incomplete trailing envelope — not verifiable** | EOF before record complete, but **independent evidence criteria not met**: preceding record invalid/missing; gap before tail; tail too short to read header prefix; header prefix declares unexpected `base_server_seq`; empty file | File externally truncated; corruption damaged a previously complete record; partial write not at expected position | **Fail recovery** for that game; preserve the original log byte-for-byte; report ambiguity (§7.3 preservation procedure) | **None — never truncate, skip, or rewrite** |
   | **B. Complete but invalid envelope** | A `\n`-terminated record is present but fails framing, checksum, or parse | CRC mismatch; declared `<len>` ≠ actual payload bytes before the `\n`; malformed header; valid framing but invalid JSON; structurally invalid envelope | **Fail recovery** for that game; preserve the original log byte-for-byte; report corruption (§7.3 preservation procedure) | **None — never truncate, skip, or rewrite** |
   | **C. Chain/semantic inconsistency** | A complete, framing-valid, CRC-valid record fails the chain: non-consecutive seqs, invalid base seq/versions, duplicate `op_id` with conflicting payload, invalid version transition, event-ordering/envelope invariant violation | Seq gap; `base_pos_version` mismatch; `move`-without-`draw_claim_failed` shaped envelope | **Fail recovery** for that game; preserve the original log byte-for-byte; report corruption (§7.3 preservation procedure) | **None — never truncate, skip, or rewrite** |

   Classification notes: class is decided by **completeness first** — EOF
   before the terminator is class A (verifiable or ambiguous) even though
   the partial bytes also fail length/CRC/parse; once a `\n` terminator is
   present the record is complete, so a length/CRC/JSON/structure failure is
   class B, never A. Payload JSON never contains a raw `\n` (§7.3 framing),
   so the first `\n` at/after a record start is its terminator candidate.
   Clean EOF (zero bytes remaining, or EOF immediately after a valid record's
   `\n`) is success, not class A. A class-B/C failure **at EOF** is still
   corruption, not truncation: being last proves nothing about ack status — a
   complete record may be a corrupted *acknowledged* operation. A class
   A-ambiguous record at EOF is **not** auto-truncated: the log is preserved
   and the game quarantined. **Round 8's "incomplete trailing envelope ⇒
   always truncate" rule is superseded by this table.**
- **Corruption/ambiguity preservation procedure (classes A-ambiguous, B, C;
   round 9).** On a class-A-ambiguous, class-B, or class-C failure recovery:
   (1) the log stays opened **read-only** — validation never mutates it, so
   the original remains byte-for-byte intact in place; (2) **no
   copy-and-repair is performed by recovery code** — the file is not
   truncated, rewritten, renamed away, or skipped past, and nothing after the
   failing record is discarded; (3) the load fails with a structured
   corruption/ambiguity report naming the **game id, file path, failing
   record's ordinal (1-based) and start byte offset, failure class
   (A-ambiguous, B, or C), and expected-vs-actual detail** (e.g.
   declared/actual length, CRC expected/computed, seq/version expected/found,
   `op_id`, evidence criteria not met) — logged loudly and surfaced to the
   operator, never reduced to a silent partial load; (4) **no `GameSession`
   and no per-game writer are created for that game** and the game is marked
   corrupt/quarantined in memory, so the writer can never append to (or bury)
   the corrupted log and commands for it are unavailable — other games are
   unaffected (loads are lazy/per-game, §7.4); (5) resuming the game
   requires **explicit operator action**: restore the log from a verified
   backup (or `.corrupt`-preserving manual repair by operator tooling that
   first copies the original aside), then re-run the read-only validation
   scan from offset 0 — recovery succeeds only if the restored file validates
   cleanly (class A-verifiable tail truncation then applies as usual).
   Recovery code itself never repairs, quarantines by rename, or deletes
   history. **Acknowledged history is never silently discarded.** CRC-32 is a
   corruption-*detection* mechanism only; it is not a guarantee against
   malicious modification (anyone who can rewrite the file can recompute a
   valid CRC — chain checks (e) catch accidents and naive edits, not a
   determined forger; file permissions/backups are the integrity boundary).
- **Writer resume & duplicate `op_id` (file).** After a **class-A-verifiable**
   truncation (only then) the writer resumes appending at the truncated EOF;
   the next operation's `base_server_seq`/`base_pos_version`/`base_game_version`
   are the last valid folded values, so the discarded incomplete envelope's
   seq numbers are reused by the next committed operation (they were never
   completed, acked, or visible) and the log stays gapless. On a clean or
   truncated-to-valid log the writer opens for append only after the
   read-only validation scan passes. `append_operation` checks the
   in-session applied-`op_id` index (rebuilt during recovery): same
   `op_id` + byte-identical payload ⇒ idempotent no-op returning the
   already-persisted seqs; same `op_id` + different payload ⇒
   `error(persistence)`, loud. Server-generated `op_id`s make the second
   case unreachable in normal flow; the check exists so a retry after an
   ambiguous failure can never double-append.
- **PG provider:** `append_operation(envelope)` inserts all event rows
  (sharing `op_id`) in **one transaction** under the unique
  `(game_id, seq)` constraint — the same logical envelope semantics as
  the file provider. Uncommitted ⇒ zero rows visible; commit ⇒ all rows
  visible, so outcome D is recovered entirely or not at all. Duplicate
  handling is inside the same transaction: rows for `(game_id, op_id)`
  already present with identical seqs/payloads ⇒ already persisted,
  commit as no-op and return the existing seqs; present with different
  payload, or a `(game_id, seq)` clash with a different `op_id` ⇒
  `error(persistence)`, loud (unreachable under the single-owner
  `GameSession` task; the constraints are the backstop).
- Validation and the memory update happen **inside the single
  `GameSession` task** — one owner, no lock contention: the session
  validates a command, builds the envelope, awaits
  `append_operation(...)` (fsync'd/committed), then folds the envelope
  into in-memory state (position, `GameHistory`, versions, penalty
  ledger, clocks), then broadcasts its events flattened in `server_seq`
  order, then sends the ack. A crash after persist but before the memory
  update is fine: recovery replays the log from scratch (§7.4). If
  persistence *fails* (disk error) the command is rejected with
  `error(persistence)` — nothing is durable (incomplete trailing record /
  rolled-back tx) and in-memory state is untouched; the client may retry.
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
| 1. Before either event persisted | No envelope (an incomplete trailing record, if any — EOF before terminator — is handled per §7.3 class A-verifiable or A-ambiguous) | Neither event: position/history/versions/ledger exactly as before the claim; claim unprocessed | Never sent (ack is post-persist) | If class A-verifiable: truncate incomplete tail; session rebuilds pre-claim state. If class A-ambiguous: game quarantined. Client reconnects, receives no delta for the claim, and may resubmit (revalidated from current state; still the claimer's turn, since no move was applied) |
| 2. After the first event's bytes written, before the second / before write completes | **No visible partial operation**: the single framed record is incomplete (unterminated/short at EOF) → class A-verifiable or A-ambiguous per §7.3; PG = uncommitted tx → rolled back, zero rows. (A *complete* but CRC/parse-invalid record is class-B corruption → load fails, log preserved — §7.3) | Identical to case 1 — replay can never expose `move` without `draw_claim_failed` | Never sent | As case 1. (Interim bytes may exist on disk physically; they are an incomplete envelope and are never folded.) |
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
2. Per unfinished game: open `events.jsonl` **read-only** and replay it
   envelope-by-envelope into a fresh session — first the §7.3 validation
   scan (terminator + length + CRC-32 + parse + chain, §7.3 checks (a)–(e)),
   classifying the first failing record per the §7.3 round-9 decision
   table: a class-A-verifiable incomplete trailing envelope is truncated to
   its start offset and fsync'd (all preceding records valid; nothing acked
   can be in it); a class-A-ambiguous, class-B complete-but-invalid, or
   class-C chain-inconsistent record **fails this game's load with the §7.3
   corruption/ambiguity report — the file is left byte-for-byte untouched,
   no session/writer is created for the game, and acknowledged history is
   never discarded** (other games load normally). Then per surviving envelope
   the chain validation: `op_id` unseen for this game, event seqs
   consecutive from `base_server_seq + 1`, `base_pos_version`/
   `base_game_version` equal to the folded versions, and version effects
   fold consistently (`pos_version` advances once per `move` event;
   `game_version` advances at most once per envelope, iff its fold changed
   non-position state — §5.2 table). Rebuild
   position **and** `GameHistory` (Zobrist hashes over the normalized
   `RepetitionKey`, §5.7 — rebuilt by replaying, not stored separately)
   **and** the clock-penalty ledger (§5.7: `pending | applied |
   waived_no_clock` per `penalty_id`; `applied_at_persist` entries fold
   into the clock basis at their own seq during replay, so the restored
   `remaining_at_last_event` already includes them exactly once) **and**
   the applied-`cmd_id`/`op_id` indexes (§7.5); restore clocks with the
   §6 clamped wall-clock delta. If clocks are now available and ledger
   entries are `pending`, run deferred catch-up (§5.7: persisted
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

The idempotency cache is **in-memory per session** and not persisted as
ack text in MVP. (Envelopes record `op_id`/`cmd_id` for recovery validation
and penalty identity, §7.3; MVP recovery does not reconstruct the original
success-ack *text*.) After a restart, however, recovery **rebuilds the
applied-`cmd_id` index from the envelopes** (§7.4 step 2): a replayed
`cmd_id` found there is rejected as a duplicate — `error(dup)` carrying
the current triple (§5.5) — and **never re-executed**, even for outcome C,
whose unchanged position/turn would otherwise let a blind retry mint a
second `draw_claim_failed` and a second penalty. The client, seeing its
command's outcome missing locally, resyncs by `server_seq` delta/snapshot
as usual (§5.3); the persisted envelope is the outcome's record. Accepted
guarantee: at-most-once application holds across restart (persisted
`cmd_id` index + semantic checks); replayed-success-ack holds only within
a session's lifetime. Persisting ack'd results is a later refinement if
telemetry shows it matters.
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
errors carry `game_id` + `server_seq` context for logs; every
rejection-without-persistence ack additionally carries the current triple
(`current_server_seq`/`current_pos_version`/`current_game_version`, §5.5)
so the client can tell "refused, still in sync" from "stale, resync".

Note: claim failure reasons split per outcome (§5.7) — `not_to_move`,
`illegal_intended_move` arrive as **outcome B** (error ack carrying the
current triple, no events, no `applied_*`); `no_repetition` /
`halfmove_below_threshold` arrive inside a successfully processed command
whose envelope events are outcomes **C** or **D**; that ack then reports
the failure reason plus the post-envelope
`applied_server_seq`/`applied_pos_version`/`applied_game_version`.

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
| Unit (game-server) | command pipeline matrix (seat/status/turn/stale/dup/evicted-dup); `server_seq` assignment (gapless, +1 per persisted event incl. record/`clock_penalty_applied` events); `pos_version`/`game_version` effects per §5.2 (**per-operation table: every row — start, plain/ending move, A/B/C/D, resign, timeout, penalty applied/deferred/waived, offer/accept, ephemeral clock changes; outcome D whose move ends the game increments `game_version` by exactly 1 total**); **non-persisting error acks carry the current triple and no `applied_*` (outcome B example §5.7; stale vs rejected distinction §5.5)**; snapshot-vs-delta decision (snapshot lands on envelope boundaries, carries all three versions + penalty ledger); clock expiry + recovery clamp; idempotency cache (**claim `cmd_id`s retained, never evicted; applied-`cmd_id` index rebuilt on recovery rejects resubmitted claims incl. outcome C**); **draw-claim outcomes A–D (§5.7): A (both modes) emits no `move` event, board/history/`pos_version` unchanged, `game_version` +1; B appends nothing (all versions unchanged, ack triple = current values); C appends only `draw_claim_failed`, `pos_version` unchanged, `game_version` +1, +120 s penalty applied/pending per ledger; D applies exactly one move (`pos_version` +1 exactly once) + `draw_claim_failed` in one envelope (`server_seq` +2 consecutive), +120 s penalty**; **clock-penalty ledger: deferred entries survive restart/replay/snapshot, catch-up on clock enablement applies exactly once (re-restart does not re-apply; crash mid-catch-up resumes remaining pending only), duplicate `clock_penalty_applied` is a no-op, no-clock games record `waived_no_clock`**; **operation-envelope crash tests (§7.3, all four boundaries: before persist / mid-envelope incomplete-or-uncommitted / after both-before-ack / after ack ⇒ both-events-or-neither, ack-loss does not lose outcome D)**; **file-recovery tests (§7.3 round-9 decision table, failure matrix): (1) process crash halfway through writing an uncommitted envelope → verifiable class-A truncation, prior ops recovered; (2) process crash after envelope fsync but before ack → complete envelope recovered, operation committed; (3) process crash after ack → complete envelope recovered, operation committed; (4) unterminated tail caused by later corruption of an acknowledged record → class A-ambiguous, game quarantined, log preserved byte-for-byte; (5) complete record with invalid CRC → class B, game quarantined, log preserved; (6) complete record with invalid JSON → class B, game quarantined, log preserved; (7) valid CRC but invalid sequence/version chain → class C, game quarantined, log preserved; (8) envelope referencing missing/invalid base state (invalid `base_server_seq`/`base_pos_version`/`base_game_version`) → class C, game quarantined, log preserved; (9) complete valid envelope present but recovery cannot verify fsync completed (no separate commit metadata) → treated as committed per log evidence, game loads normally; (10) every acknowledged operation present after recovery — corruption/ambiguity cases assert original bytes unchanged**; duplicate `op_id` idempotent/conflict cases both providers |
| Integration (in-proc axum) | upgrade auth: cookie ok, ticket ok, ticket replay ⇒ 401, expired ticket ⇒ 401; hello/welcome; reconnect replaces connection; ping/pong; protocol error mapping; **outcome-B ack flows (rejected ≠ stale: in-sync client needs no resync after B; triple-ahead client resyncs by delta, not snapshot)**; **claim-outcome replay across reconnect (delta reproduces the identical event flow; snapshot and delta paths agree on `pos_version`/`game_version`/penalty state after recovery); deferred-penalty catch-up events delivered in-band on reconnect after clock enablement** |
| E2E (two real WS clients, tokio-tungstenite dev-dep) | full game to checkmate; drop/reconnect mid-game with delta sync; drop + server restart with snapshot resync; duplicate cmd_id after ack loss; server restart after outcome D (and after a crash at each §7.3 boundary) ⇒ reconnect snapshot/delta consistent with live state |
| **Browser E2E (MVP phase P4)** | Dioxus web client + server host: two browser contexts play a complete game online; reconnect after refresh — **belongs to the playable-MVP milestone, not post-MVP** |