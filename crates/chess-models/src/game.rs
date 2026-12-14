//! Game domain types: lifecycle, seats, results, draw state, snapshots
//! (§5, §6.2).

use serde::{Deserialize, Serialize};

use crate::id::{GameId, GameVersion, PlayerId};

/// Seat side / piece color (§5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    White,
    Black,
}

/// Game lifecycle state — the five states of §5.1 are exhaustive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleState {
    WaitingForPlayers,
    Ready,
    Active,
    Finished,
    Archived,
}

/// Terminal game result (§5.3). `Cancelled` covers the Resign-like
/// cancellation outcome modelled in §5.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameResult {
    WhiteWin,
    BlackWin,
    Draw,
    Cancelled,
}

/// One seated player bound to a color (§5.2; overview.md §4 `PlayerSeat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerSeat {
    pub player_id: PlayerId,
    pub color: Color,
}

/// A pending draw offer (§5.5). `created_at_version` is the game version
/// at which the offer was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PendingDrawOffer {
    pub offerer_player_id: PlayerId,
    pub created_at_version: GameVersion,
}

/// Which draw rules are currently claimable (§5.6), as exposed by the
/// snapshot. The flags never terminate the game — only a granted claim
/// does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ClaimableDraws {
    pub threefold_repetition: bool,
    pub fifty_move: bool,
}

/// Full game state for synchronization (§6.2) — the `Snapshot` payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSnapshot {
    pub game_id: GameId,
    pub version: GameVersion,
    pub lifecycle_state: LifecycleState,
    pub initial_fen: String,
    pub current_fen: String,
    pub seats: Vec<PlayerSeat>,
    pub side_to_move: Color,
    pub halfmove_clock: u32,
    pub move_count: u32,
    /// `None` while the game is not finished (§6.2 `result?`).
    pub result: Option<GameResult>,
    pub pending_draw_offer: Option<PendingDrawOffer>,
    pub claimable_draws: ClaimableDraws,
    /// RFC 3339 (see crate docs).
    pub created_at: String,
    /// RFC 3339 (see crate docs).
    pub updated_at: String,
}
