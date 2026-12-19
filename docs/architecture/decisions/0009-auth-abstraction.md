# ADR-0009 — Authentication Abstraction: `SessionVerifier`/`AuthProvider`; Real Provider Deferred

- **Status:** **Approved** (rev. 2 — owner-approved 2026-12-15, commit ref
  `0a3ddab`; the P3-M2 architecture-decision gate is now closed. The
  deferral boundary and the dev/test guest-session scope were already
  owner-approved decisions (`multiplayer.md` §14 #1/#6, approved
  2026-12-14).)
- **Date:** 2026-12-13 (rev. 2: 2026-12-14)
- **Companion:** [multiplayer.md](../multiplayer.md) rev. 11 §9 (normative;
  §9.6 amended by the Round 49 rev. 4 amendments), §14 (owner decisions,
  approved 2026-12-14), §14A (decisions D-1…D-12 — **all approved**,
  2026-12-15/16/19; D-3/D-5/D-9 amended in place with ADR-0005 rev. 4; D-12
  added with ADR-0005 rev. 5), §14B (AM-1…AM-4, approved 2026-12-19);
  [ADR-0006](0006-protocol-and-auth.md) rev. 4
  D-2/D-3/D-5 (protocol-side consequences, **Approved 2026-12-14**).

## Context

Phase 2 consolidation requires authenticated WebSocket sessions but the
**real auth provider is deferred to P5 — owner-approved 2026-12-14**
(`multiplayer.md` §9.5, §14 decision #1). Building the protocol/persistence milestones (P3-M1–M3) against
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
   is checked per command inside the transaction (§8.2 step 6).
4. Authorization is enforced **server-side**; client checks are convenience
   only (root AGENTS.md).
5. Desktop/mobile WebView cookie state may be unreliable (platform spike,
   platform-support.md) — a ticket fallback path must exist.
6. **Dev/test guest sessions stay in-memory** (owner-approved decision #6,
   2026-12-14 — `multiplayer.md` §9.3/§14): they are not persisted across
   server restarts; seeded identities retain deterministic `PlayerId`
   values; after a restart a client **re-authenticates with its seeded
   credential** and resumes from durable game/seat state — automatic
   session recovery is **not** promised.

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
  file persistence adapter, ADR-0005 rev. 4 §7).

### 4. Real provider — deferred (owner-approved 2026-12-14)

- The deferral boundary itself is now an **owner-approved decision**
  (decision #1, `multiplayer.md` §9.5/§14, 2026-12-14): the real auth
  provider (session store, registration/login flow, credential hashing,
  token/cookie policy) **is deferred to P5**. Provider *selection* remains
  an open decision to be made in P5; the deferral of the integration is
  not.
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
- **rev. 2 (2026-12-14):** Stage 2.0 — record the owner-approved Phase 2
  decisions (`multiplayer.md` §14, approved 2026-12-14): decision #1 —
  real-provider deferral to P5 is approved (provider selection still open
  at P5; P3-M4 remains buildable/testable against the in-memory verifier,
  production readiness still requires a real provider); decision #6 —
  dev/test guest sessions stay in-memory, not persisted across restarts,
  restart-resume is re-authentication with the seeded credential, not
  automatic session recovery (new constraint 6). Companion refs updated to
  `multiplayer.md` rev. 4 and ADR-0006 rev. 4. ADR status remains
  Proposed — the owner's approval of these decisions does not approve the
  ADR itself.
- **Rev. 2 note (2026-12-14, Stage 2.5):** the header status previously
  conflated the ADR's status with the owner-approved decisions; it is
  now stated explicitly — **Proposed**, with the decisions' approval
  recorded inside it. Companion ref updated to `multiplayer.md` rev. 5
  (§9 normative; §14A proposals noted as not owner-approved). No
  technical content changed; no revision bump. Recorded in review-notes
  round 24.
- **Rev. 2 note (2026-12-14, Stage 2.6):** companion ref updated to
  `multiplayer.md` rev. 6 (§9.6 bearer invitation redemption + hashing
  contract; §4.5 rules 6–7 first-frame sequence; §14A D-5 updated in
  place — all still proposed). The `SessionVerifier`/`AuthProvider`
  abstraction and upgrade-time auth are unchanged; the invitation-token
  hashing contract in §9.6 is the *token* side (P3-M2 scope), not the
  session/transport side this ADR governs. No technical content changed;
  no revision bump. Recorded in review-notes round 25.
- **Rev. 2 note (2026-12-15, Stage 2.7):** companion ref updated to
  `multiplayer.md` rev. 7 (§9.6 bearer-wording reconciliation — the rev. 5
  "presenting player is not the one being seated" clause marked superseded;
  domain-separation wording corrected; §8.8 CreateGame idempotency —
  principal-derived `player_id` keying reinforces this ADR's rule that
  identity comes only from the verified principal; §14A D-5 amended in
  place — still proposed). The `SessionVerifier`/`AuthProvider`
  abstraction is unchanged. No technical content changed; no revision
  bump. Recorded in review-notes round 26.
- **Rev. 2 note (2026-12-15, Stage 2.9):** companion ref updated to
  `multiplayer.md` rev. 8 (Stage 2.8 cryptography finalization + Stage 2.9
  in-rev. 8 corrections — AAD creator-identity reconstruction from
  `create_requests.player_id`, retention coordination; the §8.8
  principal-derived keying continues to reinforce this ADR's rule that
  identity comes only from the verified principal). The
  `SessionVerifier`/`AuthProvider` abstraction is unchanged. No technical
  content changed; no revision bump. Recorded in review-notes round 28.
- **Approved (2026-12-15, Stage P3-M2):** owner approval of rev. 2 recorded
  (commit ref `0a3ddab`); the P3-M2 architecture-decision gate is closed.
  The `SessionVerifier`/`AuthProvider` abstraction, upgrade-time binding, and
  in-memory dev/test implementation are approved as written. No technical
  content changed; no revision bump. Recorded in review-notes round 29.
