# ADR-0006 — WebSocket Protocol (Protobuf) and Authentication (Abstraction)

- **Status:** **Approved — 2026-12-14** (explicit project-owner approval
  of **rev. 4** — owner decisions recorded 2026-12-14: invitation-token
  join secret (D-5), protoc pinning policy approved, provider deferral
  approved; details deferred to ADR-0009 rev. 2; satisfies the
  architecture-decision gate for P3-M1)
- **Date:** 2026-12-08 (rev. 4: 2026-12-14; approval recorded 2026-12-14)
- **Supersedes:** revs. 2–3 — rev. 2 (2026-12-12): JSON envelopes,
  three-version scheme (`server_seq`/`pos_version`/`game_version`),
  per-session ack cache, and concrete auth mechanisms (Argon2id, session
  cookies, JWT discussion); rev. 3 (2026-12-13): Protobuf mandated for
  Phase 2. Neither is authoritative; rev. 4 is.
- **Companion:** [multiplayer.md](../multiplayer.md) rev. 11 §4 (protocol),
  §6 (sync), §8 (idempotency), §9 (auth), §10 (errors) — the authoritative
  contract (rev. 11: Round 55 transactional-outbox notification intent per
  ADR-0005 rev. 5 §13 — §7.3 DDL/§7.3d/§14A D-12, with §14B AM-1…AM-4;
  rev. 10: Round 49 persistence amendments per ADR-0005 rev. 4 —
  repository-generated `GameId` + recoverable `CreatedGame`
  (§7.2/§8.8/§9.6) and durable pending draw-offer (§5.5/§6.2/§7.3/§14A
  D-11); rev. 9: Stage 3.0 P3-M3 persistence-design finalization
  (§7.2/§7.3); rev. 8: Stage 2.8 invitation-recovery cryptography + Stage
  2.9 in-rev. 8 corrections; rev. 7: Stage 2.7 CreateGame idempotency and
  state-transition consistency; rev. 6: Stage 2.6 protocol-contract
  consistency review; rev. 5: Stage 2.5 documentation reconciliation;
  rev. 4's owner-approved decisions preserved). [ADR-0009](0009-auth-abstraction.md) rev. 2 for the auth
  abstraction. Generated wire types live in `chess-protocol` (ADR-0003
  rev. 3).

## Context

Two entry paths reach game state: Dioxus server functions and the game
WebSocket. rev. 2 resolved the ticket-auth contradiction and pinned sequence
semantics on a JSON envelope model. Phase 2 consolidation
(`multiplayer.md` rev. 8; introduced at rev. 4) replaces that model:

- **Wire format:** binary **Protobuf** (`ClientMessage`/`ServerMessage` oneofs),
  not JSON envelopes.
- **Versioning:** a **single per-game `version: u64`** replaces the
  three-version scheme; idempotency moves from a per-session ack cache to a
  **DB-enforced** `UNIQUE (game_id, player_id, command_id)` key.
- **Auth:** concrete mechanisms (Argon2id, cookies, JWT rejection) are
  **deferred** behind the `SessionVerifier`/`AuthProvider` abstraction; the
  real-provider deferral is **owner-approved** (2026-12-14 — ADR-0009 rev. 2,
  `multiplayer.md` §9.5, §14 #1).

## Decisions

### D-1. Transport, framing, and wire format

- Plain **axum 0.8 WebSocket route** `GET /ws/game` (ADR-0001 option A).
- Frames are **binary Protobuf** messages; WebSocket subprotocol
  **`chess.v1.protobuf`**, negotiated at upgrade — a client that does not
  offer it is rejected (HTTP 401/400) before any frame exists.
- One frame = one `ClientMessage` (client→server) or one `ServerMessage`
  (server→client). No application-layer batching or fragmentation.
- Envelope shapes, the operation surface, and move-acceptance messages are
  normative in `multiplayer.md` §4.2–§4.4. Client→server message set:
  `CreateGame | JoinGame | StartGame | MakeMove | ClaimDraw | OfferDraw |
  CancelDrawOffer | RespondDrawOffer | Resign | RequestSync | Ping`.
  Server→client: `ConnectionReady | CommandAck | GameEvent | Snapshot |
  Error | Pong`.
- The message set is unchanged, but `JoinGame` carries `game_id` +
  `invitation_token` and `CreateGame` carries the creator's color choice
  (White | Black, White default) — owner-approved decisions #4/#5
  (2026-12-14); envelope shapes and the invitation-token contract are
  normative in `multiplayer.md` §4.2, §9.6.
- `axum::extract::ws` provides the upgrade and tungstenite types — **no
  direct `tokio-tungstenite` dependency in `game-server`** for serving;
  tokio-tungstenite is a **dev-dependency only**, for E2E test clients.
  Rejected: Dioxus fullstack stream helpers (one-directional ergonomics, no
  upgrade-time auth hook); JSON/msgpack framing (Protobuf gives typed,
  forward-compatible messages with reserved-number discipline, §4.5).

### D-2. Protocol versioning and compatibility (normative)

- **Both** the subprotocol name and an in-band envelope `protocol_version`
  (`major`/`minor`) are validated; the envelope wins on conflict, the
  subprotocol is the fast-path pre-frame handshake (`multiplayer.md` §4.7).
- Never reuse a Protobuf field/variant number — removed numbers are
  **reserved** in the `.proto` source. Never change an existing field's
  meaning or wire type. Prefer new optional fields / new oneof variants;
  additive changes bump `minor`; semantic changes require a new `major`
  (new subprotocol name, e.g. `chess.v2.protobuf`).
- **Major mismatch** ⇒ `Error(PROTOCOL_VERSION_UNSUPPORTED)` + close. Minor
  skew tolerated (additive fields ignored by the older side). Unknown
  `oneof` variants: client→server ⇒ `INVALID_COMMAND`, connection stays up;
  server→client ⇒ client logs and skips.
- Tooling: `prost-build` in `chess-protocol/build.rs`; `.proto` in
  `chess-protocol/proto/`; **`protoc` required** in dev + CI, **not
  vendored**; exact protoc version **pinned in the P3-M1 build documentation**
  — owner-approved decision #2 (2026-12-14): pin the latest stable `protoc`
  available at P3-M1 start (`multiplayer.md` §4.6, §14); CI protobuf-check
  job fails on stale generated code or missing/wrong-version `protoc`;
  **generated types are committed** and diff-checked so consumers without
  `protoc` can build.

### D-3. Authentication happens at upgrade, behind an abstraction

- Identity is resolved **during the HTTP upgrade**, before any WebSocket
  frame exists, via the `SessionVerifier` trait (`game-server::security`,
  ADR-0009): web uses the session **cookie** on the upgrade request;
  desktop/mobile WebView may use a **single-use ticket** (`?ticket=`, TTL
  ~30 s, ≥128-bit random, issued by an authenticated server function,
  consumed via `remove_if_valid()` — concurrent replay ⇒ exactly one winner,
  loser gets 401).
- The `SessionVerifier` resolves a `VerifiedPrincipal` (stable `PlayerId`)
  **before** `WebSocketUpgrade` completes; failure ⇒ HTTP 401. On success the
  server binds `ConnectionId → VerifiedPrincipal` and sends
  `ConnectionReady`.
- **No client-supplied identity is ever trusted** — identity fields in
  commands are ignored; membership/authorization is checked per command
  against the verified principal (`multiplayer.md` §9.4, §8.2 step 6).
- Log hygiene: `?ticket=` redacted in `/ws/game` access/span logs.
- The **invitation token** (`multiplayer.md` §9.6 — owner-approved decision
  #5, 2026-12-14) is a **game-join secret**, not a transport credential: it
  authorizes seat membership at `JoinGame` and is distinct from (and never
  interchangeable with) the upgrade-time WS ticket; see D-5.
- Alternative rejected: first-message auth — the connection would be live
  before identity exists (race windows, awkward error paths), with no upside.
- **Concrete credential/session mechanisms (Argon2id, token stores, JWT
  rejection) are deferred** to the real provider — deferral owner-approved
  2026-12-14 (ADR-0009 rev. 2); P3-M1–M3 proceed against the abstraction +
  in-memory dev implementation, which config validation rejects under the
  production flag.

### D-4. Sequences, idempotency, and sync (single version)

- **One per-game `version: u64`**, starting at 0, **+1 per accepted mutating
  command** (any lifecycle change, move, draw outcome, resignation,
  cancellation). It is the resync anchor, the ack watermark, and the
  optimistic-concurrency token. The rev. 2 three-version scheme
  (`server_seq`/`pos_version`/`game_version`) and the per-operation increment
  table are **superseded** (`multiplayer.md` §6.1).
- Every mutating command carries `command_id` (UUID, client-generated,
  unique per player per game) and `expected_version`; `CreateGame` carries
  `command_id` only — no prior version exists (documented exception,
  `multiplayer.md` §4.2).
- **Idempotency is DB-enforced**: `UNIQUE (game_id, player_id, command_id)`
  + `payload_hash` duplicate detection inside the §8.2 transaction —
  same-payload replay returns the **stored result**; different-payload ⇒
  `DUPLICATE_COMMAND`. The rev. 2 per-session 256-entry ack cache and its
  "replayed-success-ack holds only within cache lifetime" caveat are
  **superseded**: replay correctness now holds for the entire lifetime of a
  game (all command records retained, `multiplayer.md` §7.6).
- **Exactly one `CommandAck` per command**, sent to the issuing connection
  (no fire-and-forget). Stale `expected_version` ⇒ `Error(STALE_VERSION)`
  carrying `current_version`, classified **requires sync**: the client
  `RequestSync`s a fresh snapshot before retrying with a new
  `expected_version` — no server-side auto-replay (`multiplayer.md` §6.2,
  §8.5, §10).
- Snapshot/subscription race, fan-out, and the client state machine are
  normative in `multiplayer.md` §6.3–§6.6.

### D-5. Invitation-token join secret (owner-approved 2026-12-14)

- Game joining is authorized by a **dedicated single-use invitation token**
  (≥128-bit CSPRNG), not by the public `game_id`; the normative definition is
  `multiplayer.md` §9.6.
- `InvitationToken` is a newtype in `chess-models` (P3-M1 shape, ADR-0003
  rev. 3); `JoinGame` carries `game_id` + `invitation_token` (§4.2).
- Issued **once** at `CreateGame` (delivered in the `CommandAck` to the
  creator only); consumed **atomically** at join — concurrent replay ⇒
  exactly one winner; unknown/consumed/expired/wrong-game tokens all fail
  identically with `NOT_AUTHORIZED` / `invalid_invitation` (§10). Stored
  **hashed only** (P3-M3). Never included in snapshots, events, lobby
  listings, or logs.
- Distinct from the D-3 WS ticket (transport credential). Milestone split:
  shapes **P3-M1**, issuance/verification/single-use consumption **P3-M2**,
  lobby sharing flow **P4**.

## Consequences

- Protocol is versioned from frame one (subprotocol + in-band envelope) so v2
  can evolve without breaking v1 clients; compatibility rules are normative
  and testable (§4.5).
- `chess-protocol` owns generated wire types (prost only, no internal deps);
  `chess-models` owns DTOs and the `InvitationToken` newtype; **all
  conversions live in `game-server`** (ADR-0003 rev. 3). No cycle: clients
  depend on `chess-protocol` without server deps.
- Ticket store, cookie session lookup, and log redaction are P3 work against
  the `SessionVerifier` abstraction; per-platform cookie behavior remains a
  P7 spike (platform-support.md). Invitation-token issuance/verification
  lands in P3-M2 create/join logic; the lobby sharing flow in P4
  (`multiplayer.md` §9.6).
- Real auth provider integration is a prerequisite for P3-M4 **production
  readiness** only (`multiplayer.md` §9.5); P3-M1–M3 are unblocked.

## Revision history

- **rev. 1 (2026-12-08):** JSON envelopes; ticket auth both at upgrade and
  via first-message exchange (contradiction); `cmd_id` + per-session ack
  cache.
- **rev. 2 (2026-12-12):** upgrade-time auth resolved (ticket `remove_if_valid`);
  three-version scheme (`server_seq`/`pos_version`/`game_version`) with
  per-operation increment table; concrete auth mechanisms (Argon2id, opaque
  session tokens, no JWTs).
- **rev. 3 (2026-12-13):** Phase 2 consolidation. Binary Protobuf wire format
  (`chess.v1.protobuf` subprotocol + in-band envelope version); single
  `version: u64`; DB-enforced idempotency (ack cache superseded); auth moved
  behind `SessionVerifier`/`AuthProvider` abstraction with concrete mechanisms
  deferred to ADR-0009 / owner decision; Protobuf tooling pinned (prost-build,
   committed generated types, CI protobuf-check). Aligned with
   `multiplayer.md` rev. 3 §4, §6, §8–§10. Status remains Proposed / Pending
   Owner Approval.
- **rev. 4 (2026-12-14):** Owner decisions recorded (`multiplayer.md` rev. 4
  §14, review-notes round 19). New D-5: separate high-entropy single-use
  **invitation-token** join secret (§9.6 normative; `JoinGame` field;
  `invalid_invitation` subcode; hashed-only storage; P3-M1 shapes / P3-M2
  logic / P4 lobby). D-1 notes the `CreateGame` color choice (White default,
  decision #4). D-2 protoc pinning policy approved (latest stable at P3-M1
  start, decision #2). D-3 records the real-provider deferral as
  owner-approved (decision #1). Aligned with `multiplayer.md` rev. 4 and
  ADR-0003 rev. 3 / ADR-0009 rev. 2. Status remains Proposed / Pending Owner
  Approval.
- **Approval (2026-12-14):** the project owner explicitly approved
  **rev. 4** (Protobuf WebSocket protocol, upgrade-time auth
  abstraction, D-5 invitation-token join secret, D-2 protoc pinning
  policy, D-3 provider deferral). No technical content changed and no
  revision bump: rev. 4 is the approved revision. This approval
  satisfies the P3-M1 architecture-decision gate (together with ADR-0003
  rev. 3); recorded in review-notes round 21. ADR-0009 rev. 2 remains
  **Proposed** (P3-M2 gate).
- **Rev. 4 note (2026-12-14, Stage 2.5):** the ADR's rev. 3 entry above
  said "Status remains Proposed" and listed the rev. 3 revision
  separately; the rev. 4 + Approval entries together record that rev. 4
  superseded revs. 2–3 and that **rev. 4 was approved the same day**.
  No status changed — the ADR remains **Approved at rev. 4**. The
   `multiplayer.md` companion reference was updated to rev. 5 (Stage 2.5
   documentation reconciliation; §14A D-1…D-5 are *proposed* owner
   decisions and do not amend this ADR until approved). Recorded in
   review-notes round 24.
- **Rev. 4 note (2026-12-14, Stage 2.6):** the `multiplayer.md`
   companion reference was updated to rev. 6 (Stage 2.6 protocol-contract
   consistency review — ack contract §4.4, `GameEvent` envelope §4.2,
   first-frame sequence §4.5 rules 6–7, bearer invitation redemption +
   hashing contract §9.6, §14A D-2/D-4/D-5 updated in place). None of
    these amends this ADR: §4's wire format and this ADR's decisions are
    unchanged, and the Stage 2.6 ack/event fields are *proposed* D-2 items
    (additive 1.0 → 1.1 minor bump at P3-M2) that would revise this ADR
    only with owner approval. No status change — **Approved at rev. 4**.
    Recorded in review-notes round 25.
- **Rev. 4 note (2026-12-15, Stage 2.7):** the `multiplayer.md`
    companion reference was updated to rev. 7 (Stage 2.7 — CreateGame
    idempotency §8.8, draw-decline transition §5.5 rule 9, terminal-move
    result delivery §4.4/§6.2/§6.4, §9.6 bearer-wording + domain-
    separation wording fixes). None of these amends this ADR: the §8.8
    path and the terminal-snapshot delivery are **server-side contracts
    with no wire-format change** (no new fields or variants), and the
    §5.5 decline transition reuses the existing `CommandAccepted` /
    `DrawOfferResponded` shapes. No status change — **Approved at
    rev. 4**. Recorded in review-notes round 26.
- **Rev. 4 note (2026-12-15, Stage 2.9):** the `multiplayer.md`
    companion reference was updated to rev. 8 (Stage 2.8 cryptography
    finalization + Stage 2.9 in-rev. 8 corrections — AAD creator-identity
    reconstruction §8.8, retention coordination §7.3/§8.8; no wire-format
    change). No status change — **Approved at rev. 4**. Recorded in
    review-notes round 28.
