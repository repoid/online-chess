# Prompt: Implement Real-Time WebSocket Communication

## Objective
Implement a secure, versioned, bidirectional real-time channel for multiplayer game events.

## Transport boundary
Keep WebSocket handling in the backend transport layer. Transport handlers should decode and validate messages, authenticate/authorize, invoke application services, and encode responses. They must not implement chess rules.

## Connection lifecycle
Define:
- connection establishment
- authentication/session association
- game subscription/join
- heartbeat or ping/pong
- idle timeout
- graceful close
- reconnect and resynchronization

Use the authentication model already established by the project. Do not put credentials in URLs unless there is a documented and secure reason.

## Message contract
Use typed, versioned messages. Include where applicable:
- protocol version
- message/request ID
- game ID
- command or event type
- game sequence/version
- payload

Define explicit error messages for malformed, unauthorized, stale, and invalid commands. Avoid leaking internal stack traces.

## Delivery and ordering
- Assign accepted game events sequence numbers on the server.
- Preserve ordering per game.
- Handle duplicate commands idempotently.
- Detect stale client state and request resynchronization.
- Do not assume socket delivery guarantees that the client applied an event.
- Use bounded outbound queues and define slow-consumer behavior.
- Isolate failures between clients.

## Security and operations
- Authenticate and authorize each subscription and command.
- Enforce message-size limits and rate limits.
- Validate every payload.
- Log connection lifecycle and protocol errors without logging secrets.
- Expose metrics for active connections, message rates, failures, and queue pressure.
- Handle graceful server shutdown and client reconnect.

## Testing
Test authentication, authorization, invalid payloads, duplicate requests, sequence gaps, reconnect, slow clients, disconnects, and simultaneous moves.

## Acceptance criteria
Real-time messages cannot bypass application validation, event order is recoverable, and clients can resynchronize after interruption.
