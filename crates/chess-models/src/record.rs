//! The persisted game record (§7, §14A D-3): the repository read model.
//!
//! [GameRecord] is the **pure-data** projection of one stored game — the
//! shape a `GameRepository` (multiplayer.md §7.2) returns from `load_game`
//! and `load_active_games`, and the shape a P3-M3 adapter reconstructs a
//! registry aggregate from. It maps the §7.3 schema fields one-to-one:
//!
//! | §7.3 storage            | [GameRecord] field                        |
//! |-------------------------|-------------------------------------------|
//! | `games.id`              | [game_id](GameRecord::game_id)            |
//! | `games.current_version` | [version](GameRecord::version)            |
//! | `games.lifecycle_state` | [lifecycle_state](GameRecord::lifecycle_state) |
//! | `games.initial_fen`     | [initial_fen](GameRecord::initial_fen)    |
//! | `games.result`          | [result](GameRecord::result)              |
//! | `games.result_reason`   | [result_reason](GameRecord::result_reason) |
//! | `games.created_at`      | [created_at](GameRecord::created_at)      |
//! | `games.updated_at`      | [updated_at](GameRecord::updated_at)      |
//! | `games.finished_at`     | [finished_at](GameRecord::finished_at)    |
//! | `games.archived_at`     | [archived_at](GameRecord::archived_at)    |
//! | `games.invitation_token_hash` | [invitation_token_hash](GameRecord::invitation_token_hash) |
//! | `games.invitation_token_encrypted` | [invitation_token_encrypted](GameRecord::invitation_token_encrypted) |
//! | `games.pending_draw_offer_player_id` + `games.pending_draw_offer_created_at_version` | [pending_draw_offer](GameRecord::pending_draw_offer) |
//! | `game_players` rows     | [seats](GameRecord::seats)                |
//! | `game_moves` rows       | [moves](GameRecord::moves)                |
//!
//! # Token safety (§9.6, §7.3)
//!
//! The record carries the invitation token **hash** only — the raw 32-byte
//! SHA-256 digest of §7.3a (`BYTEA` at rest) — and, once P3-M3's encrypted
//! recovery lands (§8.8), the AES-256-GCM envelope bytes. **No plaintext
//! token** is ever part of a [GameRecord]; the redacting
//! [InvitationToken](crate::InvitationToken) type cannot appear here, and
//! the §7.3b security invariant (no stored ack payload contains a token)
//! is untouched by this type.
//!
//! # Move history (§7.5)
//!
//! The **authoritative** move record is the ordered [GameMove::uci] list
//! plus [initial_fen](GameRecord::initial_fen); reconstruction applies each
//! UCI in [ply](GameMove::ply) order through chess-core. [GameMove::san] is
//! **derived** and display-only — never an input to reconstruction.
//!
//! # Timestamps
//!
//! All timestamps are **RFC 3339 strings**, like
//! [GameSnapshot](crate::GameSnapshot) — the §2 allow-list excludes any
//! date/time crate from this layer.
//!
//! # Not in this type
//!
//! The `game_commands` idempotency rows and the `create_requests` index are
//! **repository-internal** concerns (§8.2, §8.8) — command records are not
//! part of the game read model, so they live in the repository, not here.
//! `GameSummary` and `ConnectionId` remain deferred (see crate docs).

use serde::{Deserialize, Serialize};

use crate::game::{GameResult, LifecycleState, PendingDrawOffer, PlayerSeat};
use crate::id::{GameId, GameVersion};

/// One persisted move row (§7.3 `game_moves`).
///
/// `uci` is the authoritative move record; `san` is the derived display
/// form (§7.5) and may be absent when the writer did not derive one —
/// reconstruction never reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameMove {
    /// 1-based ply within the game (§7.3: `UNIQUE (game_id, ply)`).
    pub ply: u32,
    /// The authoritative UCI move string (§4.2, §7.5).
    pub uci: String,
    /// Derived SAN for display only (§7.5); `NULL`-able at rest (§7.3).
    pub san: Option<String>,
    /// RFC 3339 string (§2).
    pub created_at: String,
}

/// The persisted game record (§7.2): the repository read model of one
/// game, mirroring the §7.3 schema (field-by-field mapping in the module
/// docs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRecord {
    /// §7.3 `games.id`.
    pub game_id: GameId,
    /// §7.3 `games.current_version` — the single monotonic version (§6.1).
    pub version: GameVersion,
    /// §7.3 `games.lifecycle_state` (§5.1).
    pub lifecycle_state: LifecycleState,
    /// §7.3 `games.initial_fen` — the authoritative reconstruction root
    /// (§7.5).
    pub initial_fen: String,
    /// The §7.3 `game_players` rows: one seat per seated player.
    pub seats: Vec<PlayerSeat>,
    /// §7.3 `games.result`; `None` unless the game is in a terminal lifecycle
    /// state (§7.4, owner-approved **OD-12**:
    /// `lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL`; archival
    /// retains the result recorded at `Finished`).
    pub result: Option<GameResult>,
    /// §7.3 `games.result_reason`, when the writer recorded one.
    pub result_reason: Option<String>,
    /// §7.3 `games.created_at` — RFC 3339 string (§2).
    pub created_at: String,
    /// §7.3 `games.updated_at` — RFC 3339 string (§2).
    pub updated_at: String,
    /// §7.3 `games.finished_at`, when the game reached `Finished`.
    pub finished_at: Option<String>,
    /// §7.3 `games.archived_at`; archival is not automated in the initial
    /// release (§7.8), so this is normally `None`.
    pub archived_at: Option<String>,
    /// §7.3 `games.invitation_token_hash` — the raw 32-byte SHA-256 digest
    /// of §7.3a (exactly 32 bytes; `BYTEA` at rest). The verification
    /// value (§9.6); **never** the plaintext token.
    pub invitation_token_hash: [u8; 32],
    /// §7.3 `games.invitation_token_encrypted` — the recovery-only
    /// AES-256-GCM envelope of §8.8 (61 bytes: key version, nonce,
    /// ciphertext, tag). `None` until P3-M3's encrypted recovery lands;
    /// the in-memory fake leaves it `None` and documents the limitation.
    /// The plaintext token is never stored, in any form.
    pub invitation_token_encrypted: Option<Vec<u8>>,
    /// §7.3 `games.pending_draw_offer_player_id` +
    /// `games.pending_draw_offer_created_at_version` (ADR-0005 rev. 4 §12):
    /// the **durable** pending draw offer. Both storage columns are set or
    /// null together; when `Some`, the offerer is a seated player.
    /// [created_at_version](PendingDrawOffer::created_at_version) is the
    /// game version **immediately before** the accepted `OfferDraw`
    /// transition incremented the version (§5.5 rule 8), and the offer is
    /// cleared in the **same transaction** as every transition that
    /// clears it — each bumping the version and recording its command
    /// atomically (§5.5 rules 3/5/6/9), so no stale offer ever survives.
    /// `load_game` and `load_active_games` reconstruct it like every other
    /// field.
    pub pending_draw_offer: Option<PendingDrawOffer>,
    /// The §7.3 `game_moves` rows in ply order — the authoritative move
    /// history (§7.5).
    pub moves: Vec<GameMove>,
}
