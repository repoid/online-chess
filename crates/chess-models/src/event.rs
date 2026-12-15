//! Game events (§4.2, §4.4).

use serde::{Deserialize, Serialize};

use crate::command::DrawRule;
use crate::game::{Color, GameResult};
use crate::id::{CommandId, GameId, GameVersion, PlayerId};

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
/// **Named set only**, extended additively in P3-M2 per §4.5 rule 3 and
/// §14A D-2 (owner-approved): the lifecycle events the contract names.
/// [GameEvent::MoveApplied] carries a fixed shape (§4.4); the lifecycle
/// variants carry only their payload — `game_id` and `version` live in
/// the outer [GameEventEnvelope] (§4.4), never in the payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    MoveApplied(MoveAcceptance),
    /// §5.1: a game was created (`WaitingForPlayers`, creator seated).
    GameCreated {
        creator_player_id: PlayerId,
        color: Color,
    },
    /// §5.1: the second seat was filled via invitation token (§5.2).
    GameJoined {
        player_id: PlayerId,
        color: Color,
    },
    /// §5.1: `Ready` → `Active` via StartGame.
    GameStarted,
    /// §5.1: creator cancelled a not-yet-started game (§14A D-1).
    GameCancelled {
        cancelled_by: PlayerId,
    },
    /// §5.3: resignation; the result is the opponent's win.
    GameResigned {
        resigned_by: PlayerId,
        result: GameResult,
    },
    /// §5.5: a draw offer became pending.
    DrawOffered {
        offerer_player_id: PlayerId,
    },
    /// §5.5: the offerer withdrew their own pending offer.
    DrawOfferCancelled {
        offerer_player_id: PlayerId,
    },
    /// §5.5: the opponent accepted or declined the pending offer.
    DrawOfferResponded {
        accepted: bool,
    },
    /// §5.6: a granted claim ended the game in a draw.
    DrawClaimGranted {
        rule: DrawRule,
    },
}

/// The outer `GameEvent` envelope (§4.4): `game_id` and the authoritative
/// post-transition `version` live here, not in the payload variant.
/// Mirrors the wire `GameEvent` message in `chess-protocol`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEventEnvelope {
    pub game_id: GameId,
    pub version: GameVersion,
    pub event: GameEvent,
}
