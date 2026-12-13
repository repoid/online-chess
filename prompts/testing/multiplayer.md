# Prompt: Test Multiplayer Correctness and Resilience

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../../docs/architecture/multiplayer.md)
> rev. 3 (authoritative server contract), the
> [ADRs](../../docs/architecture/decisions/), or the
> [implementation roadmap](../../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** the "sequence too old for
> incremental replay" scenario — recovery is a snapshot resync from the
> client watermark under a single per-game `version: u64` (multiplayer.md
> §6.2); the test intent (stale client ⇒ resync, no lost/duplicate state)
> remains valid. Core invariants, authorization checks, and idempotency
> scenarios remain valid; nothing below was deleted.

## Objective
Build integration and system tests that verify multiplayer games remain consistent under normal operation and network failure.

## Core invariants
- The server is the only authority for online game state.
- Each accepted move advances the game version/sequence exactly once.
- A move is applied only for an authorized player and the correct turn.
- Both players eventually converge on the same authoritative state.
- Duplicate commands do not apply twice.
- Rejected commands do not mutate the game.
- Reconnection restores a consistent state.

## Scenarios
Test:
1. Two clients join the same game.
2. A valid move is submitted and broadcast.
3. An illegal move is rejected.
4. A player attempts to move out of turn.
5. A nonparticipant attempts to submit a move.
6. Both players submit moves concurrently.
7. A command is retransmitted after a timeout.
8. A client receives a duplicate event.
9. A client reconnects with the last known sequence.
10. A client reconnects with a sequence too old for incremental replay.
11. A client disconnects while a move is being processed.
12. Persistence fails during move processing.
13. The server restarts and restores an active game.
14. A slow client accumulates outbound messages.
15. A game ends while a client is disconnected.

## Test architecture
Use deterministic test fixtures and controllable clocks where timeouts are involved. Prefer an in-process test server or test transport for most tests; reserve end-to-end tests for critical workflows.

Do not make tests depend on arbitrary sleeps. Use synchronization primitives, explicit acknowledgements, or bounded polling.

## Observability
Assert useful error codes and state transitions, not only that a connection closed. Ensure tests do not expose secrets in logs.

## Acceptance criteria
The test suite demonstrates correct authorization, ordering, idempotency, recovery, persistence behavior, and convergence of both clients under failure conditions.
