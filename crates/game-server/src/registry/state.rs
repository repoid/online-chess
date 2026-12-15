//! In-memory registry state: the per-game aggregate and the four maps
//! behind the registry mutex.
//!
//! This is the "in-memory repository implementation" of P3-M2 (§2): games,
//! per-game serialization locks, the §8.2 idempotency record store, and the
//! §8.8 `create_requests` store. Durable persistence (PostgreSQL, P3-M3)
//! replaces the maps without changing the pipeline.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chess_core::{ChessGame, DrawClaimRule};
use chess_models::{
    ClaimableDraws, Color, GameResult, GameSnapshot, LifecycleState, PendingDrawOffer, PlayerSeat,
};
use chess_models::{CommandId, GameId, GameVersion, PlayerId};

use crate::tokens::TOKEN_BYTE_LEN;

use super::CommandAck;

/// The authoritative state of one game (§6.1, §6.2): the chess game plus
/// everything the multiplayer contract adds around it.
pub(crate) struct GameAggregate {
    pub game_id: GameId,
    /// The single monotonic version: starts at 0, +1 per accepted
    /// state-changing command (§6.1).
    pub version: GameVersion,
    pub lifecycle: LifecycleState,
    pub chess: ChessGame,
    pub initial_fen: String,
    pub seats: Vec<PlayerSeat>,
    pub pending_offer: Option<PendingDrawOffer>,
    pub result: Option<GameResult>,
    /// SHA-256 digest of the invitation token (§9.6); the plaintext exists
    /// only in the single `GameCreated` ack.
    pub token_digest: [u8; TOKEN_BYTE_LEN],
    /// Set once the token has been redeemed (§9.6: single use).
    pub token_consumed: bool,
    /// RFC 3339 strings (§2).
    pub created_at: String,
    pub updated_at: String,
}

impl GameAggregate {
    /// A freshly created game: `WaitingForPlayers`, creator seated on
    /// `color`, version 0, result `None` (§5.1, §8.8).
    pub(crate) fn new(
        game_id: GameId,
        creator: PlayerId,
        color: Color,
        token_digest: [u8; TOKEN_BYTE_LEN],
        created_at: String,
    ) -> Self {
        let chess = ChessGame::new();
        let initial_fen = chess.to_fen();
        Self {
            game_id,
            version: GameVersion(0),
            lifecycle: LifecycleState::WaitingForPlayers,
            chess,
            initial_fen,
            seats: vec![PlayerSeat {
                player_id: creator,
                color,
            }],
            pending_offer: None,
            result: None,
            token_digest,
            token_consumed: false,
            updated_at: created_at.clone(),
            created_at,
        }
    }

    pub(crate) fn seat_of(&self, player: PlayerId) -> Option<PlayerSeat> {
        self.seats
            .iter()
            .copied()
            .find(|seat| seat.player_id == player)
    }

    /// The free color, if any (§5.2): White first, then Black.
    pub(crate) fn free_color(&self) -> Option<Color> {
        let white_taken = self.seats.iter().any(|s| s.color == Color::White);
        let black_taken = self.seats.iter().any(|s| s.color == Color::Black);
        match (white_taken, black_taken) {
            (false, _) => Some(Color::White),
            (true, false) => Some(Color::Black),
            _ => None,
        }
    }

    /// §6.1: advance the version by exactly 1 and stamp `updated_at`.
    pub(crate) fn bump(&mut self, now: &str) {
        self.version.0 += 1;
        self.updated_at = now.to_string();
    }

    /// The §6.2 snapshot. `claimable_draws` is only computed while the game
    /// is `Active`; a finished or not-yet-started game reports the default
    /// (all false). `updated_at` is the aggregate's own last-transition
    /// stamp (§6.1: `bump` sets it).
    pub(crate) fn snapshot(&self) -> GameSnapshot {
        let claimable_draws = if self.lifecycle == LifecycleState::Active {
            let rules = self.chess.claimable_draws();
            ClaimableDraws {
                threefold_repetition: rules.contains(&DrawClaimRule::ThreefoldRepetition),
                fifty_move: rules.contains(&DrawClaimRule::FiftyMove),
            }
        } else {
            ClaimableDraws::default()
        };
        GameSnapshot {
            game_id: self.game_id,
            version: self.version,
            lifecycle_state: self.lifecycle,
            initial_fen: self.initial_fen.clone(),
            current_fen: self.chess.to_fen(),
            seats: self.seats.clone(),
            side_to_move: crate::conv::color_from_core(self.chess.side_to_move()),
            halfmove_clock: self.chess.halfmove_clock(),
            move_count: self.chess.move_count() as u32,
            result: self.result,
            pending_draw_offer: self.pending_offer,
            claimable_draws,
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
        }
    }
}

/// One accepted command's recorded result for idempotent replay (§8.2
/// steps 2–3): the payload hash it was accepted under and the exact ack
/// that was returned. Only **accepted** commands are recorded; rejections
/// are not.
#[derive(Clone)]
pub(crate) struct RecordedCommand {
    pub payload_hash: [u8; 32],
    pub ack: CommandAck,
}

/// The registry's four maps, all behind one mutex. Lock order is strictly
/// **per-game lock → registry mutex** (never the reverse); the create path
/// (§8.8) takes the new game's per-game lock *before* the registry mutex,
/// so `GameCreated` serializes with every later command for that game.
///
/// `commands` is the §8.2 idempotency store — key `(game_id, player_id,
/// command_id)`, exactly the key of §8.2 step 2. `create_requests` is the
/// §8.8 CreateGame store — key `(player_id, command_id)`; there is no game
/// row yet, so the per-game key of §8.2 cannot exist at creation time.
#[derive(Default)]
pub(crate) struct RegistryState {
    pub games: HashMap<GameId, GameAggregate>,
    /// Per-game serialization locks (§8.2 step 4), created on demand by
    /// `GameRegistry::game_lock`. Commands for unknown game ids are
    /// rejected by a preflight existence check before any lock is
    /// allocated, and the create path (§8.8) reclaims the entry it
    /// allocated when it loses a duplicate creation race, so in steady
    /// state there is one entry per live game.
    pub locks: HashMap<GameId, Arc<Mutex<()>>>,
    pub commands: HashMap<(GameId, PlayerId, CommandId), RecordedCommand>,
    pub create_requests: HashMap<(PlayerId, CommandId), RecordedCommand>,
}
