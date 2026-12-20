//! The persistence boundary (§7.2, §14A D-9).
//!
//! [GameRepository] is the §7.2 abstraction every persistence provider
//! implements (§7.1: PostgreSQL in production, the file adapter for
//! dev/test). The repository owns the **complete** state-dependent
//! transaction (§14A D-9, normative): the early idempotency lookup, the
//! per-game row lock (§8.2 step 4), the post-lock idempotency re-lookup,
//! membership/authorization, lifecycle preconditions, legality/turn
//! validation, the expected-version check, the candidate transition
//! **computed by the repository from the locked rows** (never a
//! caller-supplied stale candidate), and the atomic persistence of the
//! transition, move rows, command record, ack payload, `resulting_version`,
//! and notification intent — all inside one transaction, committed before
//! anything is visible to the caller (§8.5 "durable before visible").
//!
//! # Async mechanism: RPITIT with explicit `Send` bounds, no new dependencies
//!
//! The trait methods return `impl Future<…> + Send` (return-position
//! impl trait in trait, stable since Rust 1.75; this workspace builds
//! with a far newer toolchain) — the desugared form of async-fn-in-trait
//! that rustc recommends for **public** traits, because it can state the
//! auto-trait bounds. The workspace has **no async runtime dependency** —
//! no `tokio`, no `async-trait`, no SQLx — so adding either would violate
//! the dependency-evaluation rule (AGENTS.md) without an existing
//! consumer to justify it. Consequences:
//!
//! - Every method's future is **`Send`**, which is what real adapters on
//!   an async runtime (P3-M3.2+: SQLx over a tokio-driven pool) require.
//! - The trait is **not object-safe** (the future type is unnamed).
//!   Adapters are therefore used **generically** — `impl GameRepository`
//!   bounds or `Arc<R> where R: GameRepository` — never as
//!   `dyn GameRepository`.
//! - If a `dyn` boundary is ever required, `async-trait` is the documented
//!   escape hatch; adopting it is a dependency decision for that milestone,
//!   not made here.
//!
//! # Scope (P3-M3.1)
//!
//! This milestone lands the trait and its transaction types plus the
//! test-only in-memory fake ([fake]). P3-M3.1b aligned the boundary with
//! ADR-0005 rev. 4 §11/§12: `create_game` generates the [GameId] and the
//! invitation token itself and returns both in the transient [CreatedGame]
//! result, and the pending draw offer is durable state on [GameRecord].
//! Deliberately **not** here: SQLx,
//! PostgreSQL, the file adapter, AES-GCM token recovery envelopes (§8.8 —
//! the fake stores `invitation_token_encrypted: None`), durable `ack_payload`
//! JSON envelopes (§7.3b), `list_open_games`/`GameSummary` (deferred to P4,
//! §14A D-3), and any `record_command_result` method (§7.2: a command
//! result recorded outside its transition would break §8.4/§8.5
//! atomicity).
//!
//! # Error mapping (§10)
//!
//! [RepoError] separates the two failure classes the §8.2 sequence
//! produces: [RepoError::Rejected] carries the §10 [GameError] of an
//! ordinary command rejection (`DUPLICATE_COMMAND`, `STALE_VERSION`,
//! membership, lifecycle, …), which surface through the sequence's own
//! rejection paths — never as opaque repository errors;
//! [RepoError::Persistence] carries a persistence/internal failure, which
//! maps to `INTERNAL_ERROR` subcode `persistence`
//! ([crate::error::persistence]) — retryable, never a client fault.

use chess_models::{
    Color, Command, CommandId, GameError, GameId, GameRecord, GameVersion, InvitationToken,
    PlayerId,
};

use crate::registry::CommandAck;

/// The input to `create_game`: the §8.8 creation transaction, expressed
/// without a [Command] (a `CreateGame` command carries no `game_id`, and
/// the repository generates it — §8.8 step 5).
///
/// Command identity and semantic creation parameters **only** (ADR-0005
/// rev. 4 §11): the caller supplies neither the [GameId] nor the
/// invitation token. The repository generates both **inside** the
/// creation transaction and returns the plaintext token exactly once,
/// transiently, in the [CreatedGame] result; the stored record carries
/// only the §9.6 digest (`games.invitation_token_hash`, §7.3a) and, for
/// the durable adapters, the §8.8 encrypted recovery envelope.
pub struct CreateGameRequest {
    /// The authenticated principal (§9.4 — never from the payload). The
    /// `create_requests` idempotency key is `(actor, command_id)` (§8.8).
    pub actor: PlayerId,
    /// The client's idempotency key for the creation (§8.1).
    pub command_id: CommandId,
    /// The creator's chosen color (§4.2; omitted color means White at the
    /// transport boundary).
    pub color: Color,
}

/// The recoverable creation result of `create_game` (ADR-0005 rev. 4 §11,
/// multiplayer.md §7.2).
///
/// Owned by the **game-server repository boundary** — not a
/// `chess-models` type — and carries the **plaintext** invitation token
/// exactly once, transiently: the [record](CreatedGame::record) carries
/// only the §7.3a digest, the registry maps this result to
/// `CommandAck::GameCreated` for the creator's single delivery, and a
/// same-key/same-payload replay returns the **original** token value
/// (§11 semantic replay — within the same repository instance's supported
/// lifetime for the in-memory fake; after a restart only the durable
/// adapters can recover it from the §8.8 envelope).
///
/// Security invariant: it derives **no** `Serialize`/`Deserialize` — the
/// token must never reach persistent serialization, logs, snapshots, or
/// events (§5/§9.6 plaintext rule). The redacting
/// [InvitationToken](chess_models::InvitationToken) keeps even accidental
/// `Debug`/`Display` formatting safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedGame {
    /// The persisted game record — digest-only token fields, never the
    /// plaintext.
    pub record: GameRecord,
    /// The freshly generated (or, on semantic replay, the original)
    /// invitation token (§9.6), held by value; transient memory only.
    pub invitation_token: InvitationToken,
}

/// One candidate transition for `commit_transition` (§7.2).
///
/// The repository does **not** trust a caller-supplied candidate state:
/// `game_id`, `command_id`, and `expected_version` are read from
/// [command](Transition::command), and the transition itself is computed
/// inside the adapter's transaction from the locked, up-to-date rows
/// (§8.2 step 10, §14A D-9). [payload_hash](Transition::payload_hash) is
/// the caller's canonical digest of the command (§7.3a, D-10); the
/// repository re-derives it with `conv::payload_hash` and fails closed on
/// mismatch.
///
/// Only commands of an **existing** game belong here: `CreateGame` goes
/// through `create_game` (§8.8 — no game row exists to lock), and `Ping`/
/// `RequestSync` are non-mutating (§4.2) and never recorded. A
/// `JoinGame` command carries its invitation token as **transient §9.6
/// input** (the redacting [InvitationToken](chess_models::InvitationToken)
/// the transport hands over for verification); the repository verifies it
/// by digest comparison (§9.6) and **never persists the plaintext** — the
/// transition object itself is transient and never stored (§7.3b).
pub struct Transition {
    /// The authenticated principal issuing the command (§9.4).
    pub actor: PlayerId,
    /// The mutating command; carries `game_id`, `command_id`, and
    /// `expected_version` (§8.1).
    pub command: Command,
    /// The raw 32-byte canonical payload digest (§7.3a, D-10).
    pub payload_hash: [u8; 32],
}

/// The outcome of a committed or replayed transition (§8.2 steps 3/5/12).
///
/// [Committed](CommitResult::Committed) carries the post-transition
/// `version` and the accepted ack; the ack's `version` always equals the
/// persisted `resulting_version` (§7.3b invariant — accepted no-ops record
/// the **unchanged** version). [Replayed](CommitResult::Replayed) carries
/// the stored ack of an earlier identical command; no state changes.
/// [CommandAck::GameCreated](crate::CommandAck::GameCreated) never appears
/// in either variant: creation acks are reconstructed by the caller per
/// §8.8 and are never stored (§7.3b security invariant).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitResult {
    /// The transition committed (§8.2 step 12); the caller may now update
    /// its projection and publish (§8.2 step 13, §8.5).
    Committed {
        /// The authoritative version after the transition — for an
        /// accepted no-op, the unchanged current version (§7.3b).
        version: GameVersion,
        /// The accepted ack (§4.4), identical to the stored one.
        ack: CommandAck,
    },
    /// An earlier identical command was found under the same idempotency
    /// key with the same payload hash (§8.2 steps 3/5); the stored result
    /// is replayed and nothing changed.
    Replayed {
        /// The stored ack of the original command (§7.3b: strict decode,
        /// version cross-check, fail closed).
        ack: CommandAck,
    },
}

/// A repository failure (§7.2, §10).
///
/// Exactly two classes, mirroring the §8.2 sequence's two failure
/// families:
///
/// - [Rejected](RepoError::Rejected): an ordinary command rejection
///   carrying the §10 [GameError] — `DUPLICATE_COMMAND`/`conflicting_payload`,
///   `STALE_VERSION`, membership/lifecycle rejections. These surface
///   through the sequence's own rejection paths and are **not** opaque
///   repository errors (§7.2).
/// - [Persistence](RepoError::Persistence): a persistence/internal
///   failure (including the §7.3b fail-closed decode violations). Maps to
///   `INTERNAL_ERROR` subcode `persistence` via
///   [crate::error::persistence] — retryable, never a client fault (§8.5,
///   §10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoError {
    /// An ordinary §10 command rejection.
    Rejected(GameError),
    /// A persistence/internal failure; the string is operator-facing
    /// detail, never client-facing text.
    Persistence(String),
}

impl RepoError {
    /// The §10 [GameError] this failure maps to: the carried rejection, or
    /// `INTERNAL_ERROR`/`persistence` for a persistence failure (§10).
    pub fn into_game_error(self) -> GameError {
        match self {
            RepoError::Rejected(error) => error,
            RepoError::Persistence(_) => crate::error::persistence(),
        }
    }
}

impl std::fmt::Display for RepoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RepoError::Rejected(error) => write!(f, "rejected: {error:?}"),
            RepoError::Persistence(detail) => write!(f, "persistence failure: {detail}"),
        }
    }
}

impl std::error::Error for RepoError {}

impl From<GameError> for RepoError {
    fn from(error: GameError) -> Self {
        RepoError::Rejected(error)
    }
}

/// The §7.2 persistence abstraction (providers: PostgreSQL §7.1, file
/// adapter §7.7, test-only in-memory fake).
///
/// **Not object-safe** — RPITIT methods return an unnamed future (see
/// module docs). Use generic bounds, not `dyn`.
pub trait GameRepository: Send + Sync {
    /// The §8.8 `CreateGame` transaction as one atomic unit (ADR-0005
    /// rev. 4 §11): the `create_requests` idempotency lookup (§8.8 steps
    /// 2–3), the repository's **own** [GameId] + invitation-token
    /// generation, the §9.6 digest computation, and the atomic insert of
    /// the game row, the creator seat, and the idempotency record (§8.8
    /// step 6).
    ///
    /// Same `(actor, command_id)` with the same payload ⇒ semantic replay:
    /// the **original** game identity **and the original token value** are
    /// returned — within the same repository instance's supported lifetime
    /// for the in-memory fake, and after a restart for the durable adapters
    /// (recovered from the §8.8 encrypted envelope; P3-M3.2/M3.3). The
    /// caller reconstructs the `GameCreated` ack from the [CreatedGame]
    /// result; the ack itself is never stored (§7.3b). A different payload
    /// under the same key ⇒ `DUPLICATE_COMMAND` (`conflicting_payload`).
    fn create_game(
        &self,
        request: CreateGameRequest,
    ) -> impl std::future::Future<Output = Result<CreatedGame, RepoError>> + Send;

    /// Load one game's record, or `None` when no game exists (§7.2).
    fn load_game(
        &self,
        game_id: GameId,
    ) -> impl std::future::Future<Output = Result<Option<GameRecord>, RepoError>> + Send;

    /// Restart recovery (§7.2, §7.7): every game with a **non-terminal**
    /// lifecycle state — `WaitingForPlayers`, `Ready`, or `Active`.
    /// Terminal states (`Finished`, `Archived`) are excluded (§7.8:
    /// finished games are retained but not recovered into the active
    /// projection).
    fn load_active_games(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<GameRecord>, RepoError>> + Send;

    /// The §8.2 transaction **in full** as one atomic unit (§7.2, §14A
    /// D-9): idempotency lookups, row lock, membership/lifecycle/legality/
    /// expected-version checks against the locked rows, the candidate
    /// transition computed by the repository, and the atomic persistence
    /// of the transition, move rows, command record, ack payload, and
    /// notification intent — committed before the caller sees anything
    /// (§8.5). There is no separate command-result recording method
    /// (§7.2).
    fn commit_transition(
        &self,
        transition: Transition,
    ) -> impl std::future::Future<Output = Result<CommitResult, RepoError>> + Send;
}

pub(crate) mod transition;

#[cfg(test)]
mod fake;
