# Prompt: Implement Backend Game Management

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../../docs/architecture/multiplayer.md)
> rev. 3 (authoritative server contract), the
> [ADRs](../../docs/architecture/decisions/), or the
> [implementation roadmap](../../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** the persistence section's
> file/Redis/PostgreSQL adapter options — Redis is excluded from the
> initial release in any role (multiplayer.md §13); the adapters are
> PostgreSQL (authoritative, §7.1) plus a file adapter for dev/test only
> (§7.7), per ADR-0005 rev. 2. Core use cases, authoritative-state
> handling, concurrency, and idempotency requirements remain valid;
> nothing below was deleted.

## Objective
Implement the application service and persistence workflow for chess games. Keep game orchestration separate from chess rules and transport handlers.

## Core use cases
- create a game
- invite or join an opponent
- start a game
- retrieve current game state
- submit a move
- resign
- offer, accept, or decline a draw
- complete a game
- retrieve move history

Implement only use cases supported by the product requirements; do not add speculative features without documenting them.

## Authoritative state
- The backend owns authoritative online game state.
- Resolve the authenticated user from the server-side session.
- Verify the user is a participant and is assigned to the relevant color.
- Verify the game is active and it is the user's turn.
- Validate moves through `chess-core`.
- Apply and persist accepted moves atomically with their event/sequence number.
- Never trust a client-supplied resulting board or game status.

## Persistence
Define repository interfaces and adapters for configured storage backends. Support the project's planned file, Redis, and PostgreSQL options where appropriate.

For durable game history, evaluate PostgreSQL or file-backed persistence according to deployment needs. Redis may be useful for ephemeral state, coordination, or caching, but do not assume Redis data is durable unless configured and operated accordingly.

Use transactions or an equivalent consistency strategy so a move cannot be persisted without its corresponding game version/event.

## Concurrency
Prevent two simultaneous commands from both advancing the same game version. Use optimistic version checks, transactions, locks, or another justified concurrency control mechanism.

Make command processing idempotent. Define behavior for duplicate request IDs.

## Security
Authorize every operation, validate inputs, enforce limits, and avoid exposing internal errors or secrets.

## Tests
Add service tests for legal and illegal moves, wrong player, wrong turn, completed game, duplicate command, concurrent submissions, persistence failure, and recovery after restart.

## Acceptance criteria
Game transitions are consistent, server-authoritative, durable according to configured storage guarantees, and independently testable without a live network.
