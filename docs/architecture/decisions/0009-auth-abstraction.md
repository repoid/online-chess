# ADR-0009 — Authentication Abstraction: `SessionVerifier`/`AuthProvider`; Real Provider Deferred

- **Status:** Proposed
- **Date:** 2026-12-13
- **Companion:** [multiplayer.md](../multiplayer.md) rev. 3 §9 (normative),
  §14 (open owner decisions); [ADR-0006](0006-protocol-and-auth.md) rev. 3
  D-2/D-3 (protocol-side consequences).

## Context

Phase 2 consolidation requires authenticated WebSocket sessions but the
**real auth provider is an open owner decision** (`multiplayer.md` §9.5,
§14 row 1). Building the protocol/persistence milestones (P3-M1–M3) against
a concrete provider (session store, registration/login flow, Argon2id,
cookie vs JWT) would couple three milestones to an undecided product choice
and risk rework. rev. 1 of ADR-0006 already committed to concrete mechanisms
(Argon2id + opaque session tokens + server-side session rows); that is now
deferred.

Constraints that must hold regardless of provider:

1. Every WebSocket connection authenticates **at upgrade**, before any frame
   exists (ADR-0006 D-2/D-3).
2. Player identity comes **only** from the verified principal; any
   client-supplied identity field is ignored (`multiplayer.md` §9.4).
3. Only **seated players** may issue mutating commands for a game; membership
   is checked per command inside the transaction (§8.2 step 4).
4. Authorization is enforced **server-side**; client checks are convenience
   only (root AGENTS.md).
5. Desktop/mobile WebView cookie state may be unreliable (platform spike,
   platform-support.md) — a ticket fallback path must exist.

## Decision

### 1. Abstraction lives in `game-server::security`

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

- `PlayerId` is a stable newtype (UUID) defined in `chess-models`; it is the
  sole identity referenced by seats (`game_players`), subscriptions, and
  command authorization.
- `SessionVerifier` is called by the WS upgrade route **before**
  `WebSocketUpgrade` completes; failure ⇒ HTTP 401 (handshake fails, no
  message exists). On success the server binds `ConnectionId →
  VerifiedPrincipal` and sends `ConnectionReady { connection_id, player_id,
  server_time }` (`multiplayer.md` §4.2, §9.2).
- `AuthProvider` is the **seam** for the future real provider; it is not
  implemented in the initial release beyond the trait.

### 2. Upgrade-time binding (two mechanisms, provider-agnostic)

1. **Web:** the session cookie rides the upgrade request (same-origin WSS).
2. **Desktop/mobile WebView:** if cookie state is unreliable, the client
   calls an authenticated server function `issue_ws_ticket(game_id_hint)`
   and connects to `wss://host/ws/game?ticket=<t>`. Tickets are single-use,
   high-entropy (≥128-bit), TTL ~30 s, consumed atomically
   (`remove_if_valid`); concurrent replay ⇒ exactly one winner, loser gets
   401. The upgrade route logs with `?ticket=` redacted.

Both mechanisms resolve through `SessionVerifier`; the transport does not
know which was used.

### 3. In-memory dev/test implementation

- An in-memory `SessionVerifier` with seeded test players is provided for
  development and tests (P3-M1–M3 need authenticated sessions without a real
  provider).
- It is enabled **only** under a dev/test feature; config validation
  **rejects** it when the production flag is set (same gating pattern as the
  file persistence adapter, ADR-0005 rev. 2 §3).

### 4. Real provider — deferred owner decision

- The real auth provider (session store, registration/login flow, credential
  hashing, token/cookie policy) **remains an owner decision** and is
  **deferred** (`multiplayer.md` §14 row 1).
- It must **not** block P3-M1–M3 (models/protocol, app foundation,
  persistence), which proceed against the abstraction + in-memory
  implementation.
- Real-provider integration **is a prerequisite for the transport milestone
  (P3-M4) reaching production readiness**: P3-M4 may be built and tested
  against the in-memory verifier, but shipping P3-M4 to real users requires a
  resolved provider.
- When resolved, the provider plugs in behind `AuthProvider`/`SessionVerifier`
  with **no changes** to the protocol, command pipeline, or persistence
  schema — that is the point of this ADR. rev. 1 of ADR-0006's concrete
  mechanisms (Argon2id, opaque tokens, no-JWT stance) are **candidate
  inputs**, not commitments; the owner decides.

## Why not other approaches

- **Commit to a concrete provider now (rev. 1 of ADR-0006)**: couples three
  milestones to an undecided product choice; if the owner later picks a
  managed provider (e.g. OAuth/OIDC), the session-row schema and login flow
  are rework. The abstraction defers the decision at ~zero cost.
- **No abstraction (inline auth in the upgrade route)**: makes the
  in-memory dev implementation and the future provider impossible to swap
  without editing transport code; violates the "transport logic independent
  of game logic / policy" rule.
- **Client-side identity fields**: explicitly forbidden (§9.4 rule 2) — any
  such field is ignored, never trusted.

## Consequences

- P3-M1–M3 proceed unblocked; P3-M4 can be built and E2E-tested against the
  in-memory verifier.
- Security invariants (§9.4) are testable now: upgrade auth (cookie ok,
  ticket ok, ticket replay ⇒ 401, expired ⇒ 401), `RequestSync` while not
  seated ⇒ `NOT_AUTHORIZED`, unauthenticated connections receive no game
  messages (`multiplayer.md` §12).
- `PlayerId` in `chess-models` is the stable identity anchor for seats,
  subscriptions, and command authorization across the eventual provider
  switch.
- Risk: the deferred provider may surface requirements (e.g. account
  linking, guest upgrade path) that touch `game_players`/schema later; those
  are additive and reviewed at resolution time, not pre-committed here.

## Revision history

- **Created (2026-12-13):** Phase 2 consolidation. Auth abstraction
  (`SessionVerifier`/`AuthProvider`, `VerifiedPrincipal`, `PlayerId`),
  upgrade-time binding (cookie + ticket), in-memory dev implementation with
  production gating, real provider deferred as owner decision. Supersedes
  the concrete-mechanism commitments in ADR-0006 rev. 1–2 D-4. Status:
  Proposed / Pending Owner Approval.
