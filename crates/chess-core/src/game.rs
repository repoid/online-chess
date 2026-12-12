use crate::{
    ChessBoard, ChessCastleRights, ChessColor, ChessError, ChessMove, ChessPiece, ChessResult,
    ChessSquare, PositionStatus,
};

/// A rules-level game cursor: current [`ChessBoard`] plus the moves
/// played to reach it.
///
/// This is deliberately only the rules aggregate. Game identity, player
/// seats, clocks, and protocol versions belong to later layers
/// (`chess-models`, Phase 3) and are not represented here (D5a).
///
/// The uncapped halfmove clock lives in [`ChessBoard`]; this type never
/// maintains a separate counter copy.
#[derive(Debug, Clone)]
pub struct GameState {
    board: ChessBoard,
    history: Vec<ChessMove>,
}

impl GameState {
    /// A new game from the standard starting position.
    pub fn new() -> Self {
        Self {
            board: ChessBoard::new(),
            history: Vec::new(),
        }
    }

    /// A game starting from a FEN position (history starts empty).
    pub fn from_fen(fen: &str) -> ChessResult<Self> {
        Ok(Self {
            board: ChessBoard::from_fen(fen)?,
            history: Vec::new(),
        })
    }

    /// The current board.
    pub fn board(&self) -> &ChessBoard {
        &self.board
    }

    /// Moves played so far, in order.
    pub fn history(&self) -> &[ChessMove] {
        &self.history
    }

    pub fn side_to_move(&self) -> ChessColor {
        self.board.side_to_move()
    }

    pub fn piece_at(&self, square: ChessSquare) -> Option<(ChessColor, ChessPiece)> {
        self.board.piece_at(square)
    }

    pub fn legal_moves(&self) -> Vec<ChessMove> {
        self.board.legal_moves()
    }

    pub fn is_legal_move(&self, mv: ChessMove) -> bool {
        self.board.is_legal_move(mv)
    }

    /// Is `color`'s king under attack? Correct for either color.
    pub fn is_in_check(&self, color: ChessColor) -> bool {
        self.board.is_in_check(color)
    }

    /// Apply a move. On error (illegal move, or game already over) the
    /// game state is left completely unchanged.
    pub fn make_move(&mut self, mv: ChessMove) -> ChessResult<()> {
        if self.board.position_status().is_terminal() {
            return Err(ChessError::GameAlreadyOver);
        }
        let next_board = self.board.apply(mv)?;
        self.board = next_board;
        self.history.push(mv);
        Ok(())
    }

    /// Status of the current single position. History-dependent game
    /// outcomes (repetition/draw claims) arrive in later milestones.
    pub fn status(&self) -> PositionStatus {
        self.board.position_status()
    }

    pub fn is_game_over(&self) -> bool {
        self.board.position_status().is_terminal()
    }

    pub fn to_fen(&self) -> String {
        self.board.to_fen()
    }

    /// Uncapped halfmove clock, owned by the current board.
    pub fn halfmove_clock(&self) -> u32 {
        self.board.halfmove_clock()
    }

    pub fn fullmove_number(&self) -> u32 {
        self.board.fullmove_number()
    }

    /// Combined castling rights for both colors.
    pub fn castling_rights(&self) -> ChessCastleRights {
        self.board.castling_rights()
    }

    /// Castling rights for one color only.
    pub fn castling_rights_for(&self, color: ChessColor) -> ChessCastleRights {
        self.board.castling_rights_for(color)
    }

    pub fn en_passant(&self) -> Option<ChessSquare> {
        self.board.en_passant()
    }

    /// FIDE position equality with another game state (counters ignored).
    pub fn same_position(&self, other: &GameState) -> bool {
        self.board.same_position(&other.board)
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChessColor::*;

    fn mv(uci: &str) -> ChessMove {
        ChessMove::parse_uci(uci).unwrap()
    }

    #[test]
    fn illegal_move_leaves_state_unchanged() {
        let mut game = GameState::new();
        let before = game.to_fen();
        assert!(game.make_move(mv("e2e5")).is_err());
        assert_eq!(game.to_fen(), before);
        assert!(game.history().is_empty());
    }

    #[test]
    fn moves_after_checkmate_are_game_already_over() {
        let mut game = GameState::new();
        for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
            game.make_move(mv(uci)).unwrap();
        }
        assert_eq!(game.status(), PositionStatus::Checkmate { winner: Black });
        assert!(game.is_game_over());
        assert_eq!(game.make_move(mv("e1e2")), Err(ChessError::GameAlreadyOver));
        assert_eq!(game.history().len(), 4);
    }

    #[test]
    fn halfmove_clock_survives_history_from_high_fen() {
        let mut game =
            GameState::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75")
                .unwrap();
        game.make_move(mv("g1f3")).unwrap();
        assert_eq!(game.halfmove_clock(), 150);
        assert_eq!(game.fullmove_number(), 75);
        assert!(game.to_fen().ends_with(" 150 75"));
        game.make_move(mv("g8f6")).unwrap();
        assert_eq!(game.halfmove_clock(), 151);
        assert_eq!(game.fullmove_number(), 76);
        // Pawn move resets the board-owned counter.
        game.make_move(mv("e2e4")).unwrap();
        assert_eq!(game.halfmove_clock(), 0);
    }

    #[test]
    fn en_passant_from_game_state() {
        let mut game = GameState::new();
        for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
            game.make_move(mv(uci)).unwrap();
        }
        assert_eq!(game.en_passant(), ChessSquare::parse("d6"));
        assert_eq!(game.side_to_move(), White);
    }
}
