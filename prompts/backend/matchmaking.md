# Prompt: Implement Matchmaking and Game Invitations

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../../docs/architecture/multiplayer.md)
> rev. 3 (authoritative server contract), the
> [ADRs](../../docs/architecture/decisions/), or the
> [implementation roadmap](../../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** public matchmaking (queues,
> ratings, leaderboards) — excluded from the initial release
> (multiplayer.md §13); initial discovery is private game creation +
> invitation/joining (§4.3). The invitation lifecycle, seat-conflict
> prevention, deterministic color assignment, and idempotency requirements
> below remain valid guidance for P3/P4; nothing was deleted.

## Objective
Design and implement a matchmaking workflow appropriate to the current product scope. Inspect existing requirements before choosing queue, invitation, or rating features.

## Functional scope
At minimum, consider:
- creating a private game/invitation
- joining a game using a valid invitation
- preventing a third player from occupying an existing seat
- handling invitation expiry and cancellation
- assigning White and Black deterministically
- notifying both players when the game is ready

If public matchmaking is required, define queue entry, cancellation, pairing, and timeout behavior separately.

## Identity and authorization
- Bind seats to authenticated user identities.
- Validate invitation ownership, expiry, and usage.
- Prevent replay or reuse of consumed invitation tokens.
- Do not expose private user information in public queue responses.

## Concurrency and reliability
- Ensure two users cannot claim the same seat concurrently.
- Ensure one user cannot be paired into multiple conflicting games unless explicitly allowed.
- Make join/cancel operations idempotent.
- Handle disconnects during pairing.
- Persist or recover pending invitations and matches according to product requirements.

## Rating-based matchmaking
Do not add rating algorithms unless requested. If ratings are included, define rating system, search widening, wait-time behavior, and anti-abuse constraints explicitly.

## Expected work
Document the state machine for invitations and matchmaking. Implement the smallest complete workflow with tests.

## Tests
Cover valid join, expired invitation, invalid token, duplicate join, simultaneous join attempts, cancellation, disconnect during pairing, and unauthorized access.

## Acceptance criteria
No game can have conflicting seat assignments, invitation lifecycle is well-defined, and matchmaking behavior is observable and testable.
