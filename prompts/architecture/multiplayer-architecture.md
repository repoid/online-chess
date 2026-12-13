# Prompt: Design the Multiplayer Chess Architecture

> **Historical requirement input — partially superseded (2026-12-13).**
> This prompt predates the Phase 2 architecture consolidation. Where it
> conflicts with [multiplayer.md](../../docs/architecture/multiplayer.md)
> rev. 3 (authoritative server contract), the
> [ADRs](../../docs/architecture/decisions/), or the
> [implementation roadmap](../../docs/architecture/implementation-roadmap.md),
> those documents win. **Superseded here:** spectator policy (functional
> requirements) — spectators are excluded from the initial release
> (multiplayer.md §13). "Replay from a known sequence number" (reconnect
> recovery) — superseded by snapshot resync from the client watermark under
> a single per-game `version: u64` (multiplayer.md §6.1–§6.2). "Choose
> serialization based on actual requirements; do not introduce binary
> serialization merely because it is fashionable" (protocol design) — the
> Phase 2 protocol is binary Protobuf, a documented decision (ADR-0006
> rev. 3, multiplayer.md §4). Core principles (server authority, validated
> moves, separated transport) remain valid; nothing below was deleted.

## Objective
Design and implement a reliable multiplayer architecture for online chess, integrated with the repository's existing Dioxus 0.7 and Rust workspace.

## Core principles
- The server is authoritative for every online game.
- Clients send player intents/moves; they do not publish authoritative game state.
- The server validates moves through `chess-core`.
- A reconnecting client can recover the current game state and missed events.
- Transport code must remain separate from chess rules and persistence.

## Functional requirements
1. Support creating, joining, starting, playing, resigning, and completing games.
2. Support two players per standard game and a clear spectator policy if spectators are implemented.
3. Associate authenticated identities with player seats; never trust a client-supplied player identity without checking the session.
4. Validate game membership, turn ownership, game status, and move legality on the server.
5. Assign each accepted game event a monotonically increasing sequence number.
6. Make command handling idempotent using a client command/request ID.
7. Detect duplicate, stale, and out-of-order commands.
8. Broadcast accepted events to both players.
9. Support reconnect, state resynchronization, and replay from a known sequence number.
10. Handle disconnects and timeouts according to explicit configurable game rules.
11. Persist enough information to restore a game after process restart.
12. Prevent one slow or disconnected client from blocking delivery to another.

## Protocol design
Define versioned request, response, and event types. Include:
- protocol version
- game ID
- command ID
- event sequence
- event type
- payload
- server timestamp where useful

Use structured, validated types rather than arbitrary JSON maps. Select serialization based on actual project requirements; do not introduce binary serialization merely for fashion.

Use WebSocket for bidirectional real-time communication unless repository constraints or a documented evaluation justify another transport. Keep transport behind an interface so another transport can be added later.

## Reliability and security
- Authenticate the connection.
- Authorize every game operation.
- Validate payload size and schema.
- Apply per-connection and per-user rate limits.
- Define heartbeat and idle-timeout behavior.
- Handle backpressure and bounded outbound queues.
- Avoid broadcasting secrets or unnecessary personal data.
- Do not treat successful socket delivery as proof that a client applied an event.
- Use acknowledgements or resynchronization where required.

## Expected work
1. Inspect existing code and document current assumptions.
2. Produce a sequence diagram for move submission and event delivery.
3. Define connection lifecycle and reconnect behavior.
4. Define event ordering, idempotency, and recovery semantics.
5. Implement a minimal vertical slice: connect, authenticate, join game, submit move, validate, persist, broadcast, reconnect.
6. Add integration tests for failure cases.

## Acceptance criteria
- Illegal moves and unauthorized commands are rejected server-side.
- Duplicate command submissions do not apply a move twice.
- Both clients converge on the same authoritative game state.
- Reconnection can recover missed events or request a full snapshot.
- A transient network failure does not corrupt persisted game state.
- Tests cover disconnects, duplicate commands, stale sequence numbers, and concurrent move attempts.
