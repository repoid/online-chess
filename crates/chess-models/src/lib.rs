//! Pure application-domain models shared across the online-chess stack.
//!
//! `chess-models` is the DTO layer of the multiplayer architecture
//! (multiplayer.md rev. 4, §2): application-domain types that flow between
//! `game-server`, `packages/api`, and the client UI without dragging in
//! chess rules or transport types.
//!
//! # Boundary rules (multiplayer.md §2, normative)
//!
//! - **No `chess-core` dependency** — domain models stay engine-agnostic;
//!   all FEN/UCI/SAN handling lives in `game-server` (§2 rules 1 and 3).
//! - **No transport types** — the wire format lives in `chess-protocol`;
//!   conversions between models and Protobuf types are `game-server`'s job
//!   (§2 rule 3).
//! - **External dependencies are limited to `serde` and `uuid`** (§2 crate
//!   table). The `tests/dependency_boundary.rs` test enforces this against
//!   the crate manifest; dev-dependencies are test-only and never shipped.
//!
//! # Timestamps
//!
//! Timestamp fields ([GameSnapshot::created_at] / [GameSnapshot::updated_at])
//! are **RFC 3339 strings**. The §2 dependency allow-list excludes `chrono`
//! (and any other date/time crate), so the model layer carries timestamps
//! as plain strings; parsing and validation belong to the persistence layer
//! that produces them (P3-M2/P3-M3). The wire protocol uses the same
//! representation (see `crates/chess-protocol/proto/chess/v1/chess.proto`).
//!
//! # Deliberately deferred types
//!
//! The approved contract names several types whose *shape* is not fixed in
//! any approved document. Inventing a shape would violate the no-invented-
//! contracts rule, so they are deferred with rationale:
//!
//! - `GameSummary` — named in §2 and the §7.2 `list_open_games` signature,
//!   but no field list exists anywhere in the contract. It lands with the
//!   lobby/read-model work (P4) or whenever the contract fixes its fields.
//! - `GameRecord` — the persisted aggregate (§7); a repository concern for
//!   P3-M2/P3-M3, not a cross-stack DTO.
//! - `ConnectionId` — named in overview.md §4 but its format is unspecified
//!   anywhere; the wire `ConnectionReady` message carries it as an opaque
//!   string until the contract fixes a shape.
//!
//! # Documented interpretations
//!
//! - **`JoinGame` carries `command_id` + `expected_version`.** The §4.2
//!   rule says *every mutating command* carries both, with `CreateGame` the
//!   sole exception; the §4.2 sketch line `JoinGame { game_id,
//!   invitation_token }` is abbreviated (the `CreateGame` sketch line is
//!   abbreviated the same way). Joining is mutating — §8.2 steps 2 and 11
//!   key idempotency and seat insertion on `(game_id, player_id,
//!   command_id)` — so [Command::JoinGame] carries both fields.
//! - **`CancelGame` (§14A D-1, implemented in P3-M2).** §4.2/§4.3 of the
//!   rev. 8 contract enumerate twelve commands including `CancelGame`
//!   (owner-approved 2026-12-15): the creator cancels a game in
//!   `WaitingForPlayers` or `Ready`, which ends `Finished` with
//!   `result = cancelled`. [Command::CancelGame] carries
//!   `command_id` + `expected_version` like every other mutating command.

//! # Invitation-token serialization safety (§9.6)
//!
//! The invitation token is a **secret**. [InvitationToken] is therefore
//! deliberately **not Serde-serializable** and [Command] deliberately
//! drops its Serde impls along with it (the transport is Protobuf):
//!
//! - `InvitationToken` implements `Debug`/`Display` in redacted form
//!   (`InvitationToken(<redacted>)`) and has no `Serialize`/`Deserialize`.
//! - [Command] keeps `Debug` (redacted through the token's `Debug`) but no
//!   Serde impls, so no application-domain serialization of a command —
//!   or of any container holding one — can expose the secret.
//! - The only read path is the explicit [InvitationToken::as_str], used at
//!   the transport boundary to build the Protobuf `JoinGame` message over
//!   the intended authenticated transport. Conversions stay in
//!   `game-server` (no `chess-models` → `chess-protocol` dependency).
//! - The compile-time half of the guarantee is enforced by trybuild
//!   compile-fail fixtures (`tests/ui/`): a fixture calls
//!   `serde_json::to_string` on each type and must fail to compile with
//!   E0277 ("the trait bound ... `serde::Serialize` is not satisfied"). If
//!   either type ever regains a `Serialize` impl, the fixture compiles and
//!   `cargo test -p chess-models` fails.
//!
//! Non-secret types ([GameSnapshot], [GameError], enums, IDs) keep Serde.

mod command;
mod error;
mod event;
mod game;
mod id;
mod invitation;

pub use command::{Command, DrawRule};
pub use error::{ErrorClassification, ErrorCode, GameError};
pub use event::{GameEvent, GameEventEnvelope, MoveAcceptance};
pub use game::{
    ClaimableDraws, Color, GameResult, GameSnapshot, LifecycleState, PendingDrawOffer, PlayerSeat,
};
pub use id::{CommandId, GameId, GameVersion, PlayerId};
pub use invitation::InvitationToken;
