//! The domain game aggregate: [`ChessGame`].
//!
//! [`ChessGame`] owns the authoritative [`GameHistory`] and exposes the
//! complete chess-domain workflow on top of it: move application,
//! position queries, game status, automatic termination, and draw
//! claims (pure evaluation plus the mutating
//! [`ChessGame::apply_draw_claim`]).
//!
//! The aggregate deliberately owns a single [`GameHistory`]; the
//! current position is always the last position snapshot in that
//! history. There is no duplicate mutable board state: the current
//! position is read through the history. The obsolete
//! [`crate::GameHistory`]-only cursor (`GameState`) was removed in M5;
//! there is no compatibility alias.
//!
//! Identity, seats, clocks, and protocol versions are excluded
//! (owner decision D5a): this type contains no game id, player id,
//! player seats, timestamps, wall-clock dependency, `server_seq`,
//! `game_version`, `pos_version`, or penalty ledgers. The applied
//! move count is derivable from the history (`move_count()`).

use crate::{
    ChessBoard, ChessCastleRights, ChessColor, ChessGameStatus, ChessMove, ChessPiece, ChessResult,
    ChessSquare, DrawClaimEvaluation, DrawClaimRule, GameHistory,
};

/// The authoritative rules-level game aggregate.
///
/// A `ChessGame` is constructed from an initial [`ChessBoard`]
/// (either the standard initial position or a FEN position) and then
/// evolved only through [`ChessGame::apply_move`] (legal moves) and
/// [`ChessGame::apply_draw_claim`] (draw claims).
///
/// All game state lives in the owned [`GameHistory`]; the current
/// position is always the last snapshot of that history.
#[derive(Debug, Clone)]
pub struct ChessGame {
    history: GameHistory,
}

impl ChessGame {
    /// A new game from the standard initial position.
    pub fn new() -> Self {
        Self {
            history: GameHistory::new(ChessBoard::new()),
        }
    }

    /// A new game from an initial position.
    ///
    /// The supplied board becomes the ply 0 initial position of the
    /// history; the initial position is retained (it is recorded as
    /// ply 0 with occurrence count 1).
    pub fn from_board(board: ChessBoard) -> Self {
        Self {
            history: GameHistory::new(board),
        }
    }

    /// A new game from a FEN position.
    ///
    /// The FEN position is recorded as the ply 0 initial position
    /// (a new known history starts there; repetitions before the
    /// supplied FEN are not invented).
    pub fn from_fen(fen: &str) -> ChessResult<Self> {
        Ok(Self {
            history: GameHistory::from_fen(fen)?,
        })
    }

    /// Reconstruct a game by replaying `moves` from `initial`.
    ///
    /// This is the aggregate-level form of
    /// [`GameHistory::reconstruct`]: every move is validated
    /// against the position it is played in, and the resulting
    /// history (positions, repetition keys, SAN, claim
    /// evaluation) is identical to the history produced by playing
    /// the same moves through [`ChessGame::apply_move`].
    pub fn reconstruct(initial: ChessBoard, moves: &[ChessMove]) -> ChessResult<Self> {
        Ok(Self {
            history: GameHistory::reconstruct(initial, moves)?,
        })
    }

    /// Reconstruct a game by replaying `moves` from a FEN initial
    /// position.
    ///
    /// Aggregate-level form of
    /// [`GameHistory::reconstruct_from_fen`]; no repetitions before
    /// the supplied FEN are invented.
    pub fn reconstruct_from_fen(fen: &str, moves: &[ChessMove]) -> ChessResult<Self> {
        Ok(Self {
            history: GameHistory::reconstruct_from_fen(fen, moves)?,
        })
    }

    /// The owned game history.
    ///
    /// The current position is the last position snapshot of the
    /// history; the number of applied moves equals the history ply.
    pub fn history(&self) -> &GameHistory {
        &self.history
    }

    /// The current position (the last snapshot of the history).
    pub fn current_position(&self) -> &ChessBoard {
        self.history.current_position()
    }

    /// The side to move in the current position.
    pub fn side_to_move(&self) -> ChessColor {
        self.current_position().side_to_move()
    }

    /// The piece (color and kind) on `square` in the current
    /// position, if any.
    pub fn piece_at(&self, square: ChessSquare) -> Option<(ChessColor, ChessPiece)> {
        self.current_position().piece_at(square)
    }

    /// Is `color`'s king under attack? Correct for either color.
    pub fn is_in_check(&self, color: ChessColor) -> bool {
        self.current_position().is_in_check(color)
    }

    /// All legal moves in the current position, in deterministic
    /// order.
    pub fn legal_moves(&self) -> Vec<ChessMove> {
        self.current_position().legal_moves()
    }

    /// Is `mv` legal in the current position?
    pub fn is_legal_move(&self, mv: ChessMove) -> bool {
        self.current_position().is_legal_move(mv)
    }

    /// Export the current position as a FEN string.
    pub fn to_fen(&self) -> String {
        self.current_position().to_fen()
    }

    /// The uncapped halfmove clock of the current position (owned by
    /// the board snapshots in the history).
    pub fn halfmove_clock(&self) -> u32 {
        self.current_position().halfmove_clock()
    }

    /// The fullmove number of the current position.
    pub fn fullmove_number(&self) -> u32 {
        self.current_position().fullmove_number()
    }

    /// Combined castling rights for both colors.
    pub fn castling_rights(&self) -> ChessCastleRights {
        self.current_position().castling_rights()
    }

    /// Castling rights for one color only.
    pub fn castling_rights_for(&self, color: ChessColor) -> ChessCastleRights {
        self.current_position().castling_rights_for(color)
    }

    /// The en-passant target square of the current position, if any.
    pub fn en_passant(&self) -> Option<ChessSquare> {
        self.current_position().en_passant()
    }

    /// Apply a legal move.
    ///
    /// The move is recorded in the history exactly once (if legal),
    /// and the current position becomes the resulting position.
    /// On error (illegal move, or the game is already over) the
    /// game is left completely unchanged.
    pub fn apply_move(&mut self, mv: ChessMove) -> ChessResult<()> {
        self.history.apply_move(mv)
    }

    /// The domain-level status of the whole game, with the
    /// precedence policy documented on [`ChessGameStatus`].
    ///
    /// Position status (`PositionStatus`) describes the current
    /// single position only; `ChessGameStatus` layers
    /// history-dependent outcomes (automatic draws, granted claims)
    /// on top. Claimable draw conditions (threefold, fifty-move)
    /// are availability queries and never appear here as terminal.
    pub fn status(&self) -> ChessGameStatus {
        self.history.game_status()
    }

    /// Whether the game has ended (checkmate, stalemate, dead
    /// position, an automatic draw, or a granted claim).
    pub fn is_terminal(&self) -> bool {
        self.status().is_terminal()
    }

    /// The terminal game result, if the game has ended.
    ///
    /// `None` while the game is ongoing; `Some(status)` when
    /// terminal, where `status` is a `Checkmate { winner }` or
    /// `Draw { reason }`. Use [`ChessGame::status`] for the
    /// ongoing status (including `Ongoing`/`Check`) in all cases.
    pub fn result(&self) -> Option<ChessGameStatus> {
        if self.is_terminal() {
            Some(self.status())
        } else {
            None
        }
    }

    /// Draw rules currently claimable by the side to move, in
    /// deterministic order (threefold, then fifty-move). Empty when
    /// the game is terminal or no claimable condition holds.
    pub fn claimable_draws(&self) -> Vec<DrawClaimRule> {
        self.history.claimable_draws()
    }

    /// Purely evaluate a draw claim by `claimer` under `rule`,
    /// optionally declaring an intended move.
    ///
    /// Never mutates the game. See
    /// [`GameHistory::evaluate_draw_claim`] for the outcome
    /// semantics (A–D).
    pub fn evaluate_draw_claim(
        &self,
        claimer: ChessColor,
        rule: DrawClaimRule,
        intended: Option<ChessMove>,
    ) -> DrawClaimEvaluation {
        self.history.evaluate_draw_claim(claimer, rule, intended)
    }

    /// Evaluate a draw claim and perform its domain transition.
    ///
    /// * Granted: the game is drawn (terminal) and the intended move
    ///   is not applied; the intended move, if any, is recorded as
    ///   claim metadata only.
    /// * FailedCurrentPosition: nothing mutates; the evaluation
    ///   carries the `PenaltyDue` signal (clock amounts and their
    ///   application belong to the game server layer).
    /// * FailedIntendedMoveLegal: exactly the intended move is
    ///   applied through the normal validated path (so any mate,
    ///   stalemate, or automatic draw produced by it takes effect).
    /// * Inadmissible: no mutation.
    pub fn apply_draw_claim(
        &mut self,
        claimer: ChessColor,
        rule: DrawClaimRule,
        intended: Option<ChessMove>,
    ) -> ChessResult<DrawClaimEvaluation> {
        self.history.apply_draw_claim(claimer, rule, intended)
    }

    /// Moves recorded so far, in order.
    pub fn moves(&self) -> &[ChessMove] {
        self.history.moves()
    }

    /// The number of applied moves (also the ply index of the
    /// current position). Derived from the history; there is no
    /// separate protocol/version counter.
    pub fn move_count(&self) -> usize {
        self.history.ply()
    }

    /// All position snapshots in order (index 0 is the initial
    /// position).
    pub fn positions(&self) -> &[ChessBoard] {
        self.history.positions()
    }

    /// The snapshot at `ply`, if that ply exists.
    pub fn position_at(&self, ply: usize) -> Option<&ChessBoard> {
        self.history.position_at(ply)
    }

    /// FIDE position equality with another game: compares the
    /// repetition identity of the current positions (counters
    /// ignored).
    pub fn same_position(&self, other: &ChessGame) -> bool {
        self.current_position()
            .same_position(other.current_position())
    }
}

impl Default for ChessGame {
    /// A new game from the standard starting position.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChessColor::*, ChessError};

    fn mv(uci: &str) -> ChessMove {
        ChessMove::parse_uci(uci).unwrap()
    }

    #[test]
    fn illegal_move_leaves_game_unchanged() {
        let mut game = ChessGame::new();
        let before = game.to_fen();
        assert!(!game.is_legal_move(mv("e2e5")));
        assert!(game.apply_move(mv("e2e5")).is_err());
        assert_eq!(game.to_fen(), before);
        assert!(game.moves().is_empty());
        assert_eq!(game.move_count(), 0);
    }

    #[test]
    fn legal_move_updates_board_and_history_exactly_once() {
        let mut game = ChessGame::new();
        let initial_fen = game.to_fen();
        game.apply_move(mv("e2e4")).unwrap();
        assert_eq!(game.move_count(), 1);
        assert_eq!(game.moves().len(), 1);
        assert_eq!(game.move_count(), game.moves().len());
        assert_eq!(game.position_at(0).map(|b| b.to_fen()), Some(initial_fen));
        assert_eq!(
            game.position_at(1).map(|b| b.to_fen()),
            Some(game.current_position().to_fen())
        );
        assert!(game.history().validate().is_ok());
        // The move was recorded exactly once.
        assert_eq!(game.moves(), &[mv("e2e4")]);
    }

    #[test]
    fn moves_after_checkmate_are_rejected() {
        let mut game = ChessGame::new();
        for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            game.apply_move(mv(uci)).unwrap();
        }
        assert_eq!(game.status(), ChessGameStatus::Checkmate { winner: Black });
        assert!(game.is_terminal());
        assert_eq!(game.result(), Some(game.status()));
        assert_eq!(
            game.apply_move(mv("e1e2")),
            Err(ChessError::GameAlreadyOver)
        );
        assert_eq!(game.move_count(), 4);
    }

    #[test]
    fn halfmove_clock_survives_from_high_fen() {
        let mut game =
            ChessGame::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75")
                .unwrap();
        // The initial position is retained in history.
        assert_eq!(game.position_at(0).map(|b| b.halfmove_clock()), Some(149));
        assert_eq!(game.move_count(), 0);
        assert_eq!(game.status(), ChessGameStatus::Ongoing);
        game.apply_move(mv("g1f3")).unwrap();
        assert_eq!(game.halfmove_clock(), 150);
        assert_eq!(game.fullmove_number(), 75);
        assert!(game.to_fen().ends_with(" 150 75"));
    }

    #[test]
    fn from_fen_retains_initial_position() {
        let game = ChessGame::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .unwrap();
        assert_eq!(game.position_at(0).map(|b| b.to_fen()), Some(game.to_fen()));
        assert_eq!(game.move_count(), 0);
        assert!(game.history().moves().is_empty());
    }

    #[test]
    fn en_passant_view_from_game() {
        let mut game = ChessGame::new();
        for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
            game.apply_move(mv(uci)).unwrap();
        }
        assert_eq!(game.en_passant(), Some(ChessSquare::parse("d6").unwrap()));
        assert_eq!(game.side_to_move(), White);
    }
}
