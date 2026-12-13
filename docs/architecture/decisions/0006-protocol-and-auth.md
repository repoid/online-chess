# ADR-0006 — WebSocket Protocol (Protobuf) and Authentication (Abstraction)

- **Status:** Proposed (rev. 3 — Phase 2 consolidation: Protobuf protocol,
  single game version, auth moved behind an abstraction; details deferred to
  ADR-0009)
- **Date:** 2026-12-08 (rev. 3: 2026-12-13)
- **Supersedes:** rev. 2 (2026-12-12) — JSON envelopes, three-version scheme
  (`server_seq`/`pos_version`/`game_version`), per-session ack cache, and
  concrete auth mechanisms (Argon2id, session cookies, JWT discussion).
- **Companion:** [multiplayer.md](../multiplayer.md) rev. 3 §4 (protocol),
  §6 (sync), §8 (idempotency), §9 (auth), §10 (errors) — the authoritative
  contract. [ADR-0009](0009-auth-abstraction.md) for the auth abstraction.
  Generated wire types live in `chess-protocol` (ADR-0003 rev. 2).

## Context

Two entry paths reach game state: Dioxus server functions and the game
WebSocket. rev. 2 resolved the ticket-auth contradiction and pinned sequence
semantics on a JSON envelope model. Phase 2 consolidation
(`multiplayer.md` rev. 3) replaces that model:

- **Wire format:** binary **Protobuf** (`ClientMessage`/`ServerMessage` oneofs),
  not JSON envelopes.
- **Versioning:** a **single per-game `version: u64`** replaces the
  three-version scheme; idempotency moves from a per-session ack cache to a
  **DB-enforced** `UNIQUE (game_id, player_id, command_id)` key.
- **Auth:** concrete mechanisms (Argon2id, cookies, JWT rejection) are
  **deferred** behind the `SessionVerifier`/`AuthProvider` abstraction; the
  real provider is an open owner decision (ADR-0009, `multiplayer.md` §9.5,
  §14).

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
  (open owner decision, `multiplayer.md` §14); CI protobuf-check job fails on
  stale generated code or missing/wrong-version `protoc`; **generated types
  are committed** and diff-checked so consumers without `protoc` can build.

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
- Alternative rejected: first-message auth — the connection would be live
  before identity exists (race windows, awkward error paths), with no upside.
- **Concrete credential/session mechanisms (Argon2id, token stores, JWT
  rejection) are deferred** to the real-provider owner decision (ADR-0009);
  P3-M1–M3 proceed against the abstraction + in-memory dev implementation,
  which config validation rejects under the production flag.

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

## Consequences

- Protocol is versioned from frame one (subprotocol + in-band envelope) so v2
  can evolve without breaking v1 clients; compatibility rules are normative
  and testable (§4.5).
- `chess-protocol` owns generated wire types (prost only, no internal deps);
  `chess-models` owns DTOs; **all conversions live in `game-server`**
  (ADR-0003 rev. 2). No cycle: clients depend on `chess-protocol` without
  server deps.
- Ticket store, cookie session lookup, and log redaction are P3 work against
  the `SessionVerifier` abstraction; per-platform cookie behavior remains a
  P7 spike (platform-support.md).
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
