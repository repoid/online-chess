//! Game events (§4.2, §4.4).

use serde::{Deserialize, Serialize};

use crate::id::{CommandId, GameVersion};

/// The authoritative record of an accepted move, carried by both
/// `CommandAck::MoveAccepted` (to the issuer) and `GameEvent::MoveApplied`
/// (to subscribers) — §4.4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveAcceptance {
    /// Echoes the client's idempotency key (§4.2).
    pub command_id: CommandId,
    /// Authoritative game version AFTER the move (§6.1).
    pub version: GameVersion,
    /// UCI as validated by the server.
    pub uci: String,
    /// SAN derived by the server via chess-core; display only (§4.4, §7.5).
    pub san: String,
    /// Resulting authoritative position (FEN).
    pub fen: String,
}

/// Domain game events (§4.2 `GameEvent`).
///
/// **Named set only** (owner decision, 2026-12-14): exactly the events the
/// approved contract names. [GameEvent::MoveApplied] is the only one with
/// a fixed shape (§4.4); further variants (game started, draw offered,
/// game finished, …) land additively in P3-M2 per §4.5 rule 3.
///
/// The envelope `version` carried by the wire `GameEvent` message equals
/// `MoveAcceptance::version` for moves (§6.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    MoveApplied(MoveAcceptance),
}
