//! The authoritative multiplayer game server foundation (roadmap P3-M2).
//!
//! `game-server` is the only crate that owns authoritative game state. It
//! holds the in-memory [GameRegistry] — the §8.2 command pipeline — plus
//! upgrade-time session verification (§9.1–§9.3), invitation-token issuance
//! and redemption (§9.6), protocol-version validation (D-4), and every
//! domain/core/protocol conversion (§2 rule 3).
//!
//! # Boundary rules (multiplayer.md §2, ADR-0003, normative)
//!
//! - **Chess rules live in `chess-core` only.** This crate calls into
//!   `chess_core::{ChessGame, ChessMove, DrawClaimRule}` for legality,
//!   draw evaluation, and FEN; it never reimplements a rule (§2 rule 1).
//! - **All conversions live here.** FEN/UCI/SAN handling and the
//!   `chess-models` ↔ `chess-core` ↔ `chess-protocol` mappings are
//!   [conv]'s job, never duplicated in a client or in the model layer.
//! - **The server is authoritative.** Client-supplied game state is never
//!   trusted; every command is validated against the registry's own
//!   position and version.
//! - **Tokens are secrets.** Invitation tokens are stored hash-only and
//!   redacted on every formatting path (§9.6); plaintext reaches a client
//!   exactly once, in the `GameCreated` acknowledgement.
//!
//! # P3-M2 scope
//!
//! Implemented: the in-memory registry, per-game keyed serialization, the
//! normative §8.2 ordering with idempotent replay, D-1 `CancelGame`, D-2
//! generic acknowledgements and lifecycle events, D-4 protocol-version
//! validation, D-5 invitation tokens, and upgrade-time authentication via
//! the ADR-0009 `SessionVerifier` abstraction.
//!
//! Deliberately **not** in P3-M2: durable persistence (PostgreSQL/Redis),
//! encrypted token recovery, distributed locking, per-connection transport
//! and event fan-out (P3-M4), and production authentication (P5). The
//! in-memory [security::InMemorySessionVerifier] exists only behind the
//! `dev-auth` feature and is never a production auth provider.
//!
//! # Idempotency and the response cache (§8.8)
//!
//! Replaying `CreateGame` must re-deliver the *original* acknowledgement,
//! including the identical invitation token. That requires remembering the
//! plaintext token somewhere, which is deliberately **not** the
//! token-verification store (hash-only). It is held in the in-memory
//! idempotency response cache keyed by `(player_id, command_id)`, wrapped
//! in the redacting [chess_models::InvitationToken] so it cannot leak
//! through `Debug`, formatting, or errors. P3-M3 replaces this ephemeral
//! cache with encrypted recovery; nothing here is durable.

pub mod conv;
pub mod error;
pub mod repository;
pub mod security;
pub mod session;
pub mod time;
pub mod version;

mod registry;
mod tokens;

pub use registry::publisher::{EventPublisher, Publication};
pub use registry::{CommandAck, GameRegistry, GameRegistryConfig, Submission};
pub use repository::{
    CommitResult, CreateGameRequest, CreatedGame, GameRepository, RepoError, Transition,
};
