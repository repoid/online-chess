//! Chess core library - facade over cozy-chess
//!
//! This crate provides a project-owned facade over the cozy-chess rules library,
//! ensuring architectural independence and a stable API for the rest of the project.

use cozy_chess::{
    Board, CastleRights, Color, FenParseError, File, GameStatus, Move, MoveParseError, PieceMoves,
};
use std::fmt;

/// Re-export core types from cozy-chess with project-owned names
pub use cozy_chess::{
    Board as CozyBoard, CastleRights as CozyCastleRights, Color as CozyColor,
    GameStatus as CozyGameStatus, Move as CozyMove, Piece as CozyPiece, Square as CozySquare,
};

/// Error types for chess operations
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChessError {
    InvalidFen(String),
    InvalidMove(String),
    IllegalMove(String),
    InvalidPromotion(String),
    ParseError(String),
}

impl fmt::Display for ChessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChessError::InvalidFen(s) => write!(f, "Invalid FEN: {}", s),
            ChessError::InvalidMove(s) => write!(f, "Invalid move: {}", s),
            ChessError::IllegalMove(s) => write!(f, "Illegal move: {}", s),
            ChessError::InvalidPromotion(s) => write!(f, "Invalid promotion: {}", s),
            ChessError::ParseError(s) => write!(f, "Parse error: {}", s),
        }
    }
}

impl std::error::Error for ChessError {}

/// Result type for chess operations
pub type ChessResult<T> = Result<T, ChessError>;

/// Game state wrapper
#[derive(Debug, Clone)]
pub struct GameState {
    board: Board,
    history: Vec<Move>,
}

impl GameState {
    /// Create a new game from the starting position
    pub fn new() -> Self {
        Self {
            board: Board::default(),
            history: Vec::new(),
        }
    }

    /// Create a game from a FEN string
    pub fn from_fen(fen: &str) -> ChessResult<Self> {
        let board: Board = fen
            .parse()
            .map_err(|e: FenParseError| ChessError::InvalidFen(e.to_string()))?;
        Ok(Self {
            board,
            history: Vec::new(),
        })
    }

    /// Get the current board
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Get the move history
    pub fn history(&self) -> &[Move] {
        &self.history
    }

    /// Get the side to move
    pub fn side_to_move(&self) -> Color {
        self.board.side_to_move()
    }

    /// Generate all legal moves as a vector
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        self.board.generate_moves(|piece_moves: PieceMoves| {
            for mv in piece_moves {
                moves.push(mv);
            }
            false
        });
        moves
    }

    /// Check if a move is legal
    pub fn is_legal_move(&self, mv: Move) -> bool {
        let mut found = false;
        self.board.generate_moves(|piece_moves: PieceMoves| {
            if piece_moves.has(mv) {
                found = true;
                return true; // abort early
            }
            false
        });
        found
    }

    /// Apply a move, returning the new game state
    pub fn make_move(&mut self, mv: Move) -> ChessResult<()> {
        if !self.is_legal_move(mv) {
            return Err(ChessError::IllegalMove(format!(
                "Move {} is not legal in current position",
                mv
            )));
        }
        self.board.play_unchecked(mv);
        self.history.push(mv);
        Ok(())
    }

    /// Get the game status (check, checkmate, stalemate, etc.)
    pub fn status(&self) -> GameStatus {
        self.board.status()
    }

    /// Check if the game is over
    pub fn is_game_over(&self) -> bool {
        matches!(self.status(), GameStatus::Won | GameStatus::Drawn)
    }

    /// Export current position as FEN
    pub fn to_fen(&self) -> String {
        self.board.to_string()
    }

    /// Get the halfmove clock (for 50-move rule)
    pub fn halfmove_clock(&self) -> u16 {
        self.board.halfmove_clock() as u16
    }

    /// Get the fullmove number
    pub fn fullmove_number(&self) -> u16 {
        self.board.fullmove_number()
    }

    /// Get castling rights for a color
    pub fn castling_rights(&self, color: Color) -> &CastleRights {
        self.board.castle_rights(color)
    }

    /// Get en passant file
    pub fn en_passant(&self) -> Option<File> {
        self.board.en_passant()
    }

    /// Check if two positions are the same per FIDE rules (for repetition detection)
    pub fn same_position(&self, other: &GameState) -> bool {
        self.board.same_position(&other.board)
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert a UCI string to a Move
pub fn parse_uci(uci: &str) -> ChessResult<Move> {
    uci.parse()
        .map_err(|e: MoveParseError| ChessError::InvalidMove(e.to_string()))
}

/// Convert a Move to UCI string
pub fn move_to_uci(mv: Move) -> String {
    mv.to_string()
}

/// Perft (performance test) function for move generation verification
pub fn perft(board: &Board, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let mut moves = Vec::new();
    board.generate_moves(|piece_moves: PieceMoves| {
        for mv in piece_moves {
            moves.push(mv);
        }
        false
    });

    if depth == 1 {
        return moves.len() as u64;
    }

    let mut nodes = 0;
    for mv in moves {
        let mut new_board = board.clone();
        new_board.play_unchecked(mv);
        nodes += perft(&new_board, depth - 1);
    }
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_position() {
        let game = GameState::new();
        assert_eq!(game.side_to_move(), Color::White);
        assert_eq!(game.halfmove_clock(), 0);
        assert_eq!(game.fullmove_number(), 1);
    }

    #[test]
    fn test_fen_parsing() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let game = GameState::from_fen(fen).unwrap();
        assert_eq!(game.to_fen(), fen);
    }

    #[test]
    fn test_legal_moves_initial() {
        let game = GameState::new();
        let moves = game.legal_moves();
        assert_eq!(moves.len(), 20);
    }

    #[test]
    fn test_perft_depth_1() {
        let board = Board::default();
        assert_eq!(perft(&board, 1), 20);
    }

    #[test]
    fn test_perft_depth_2() {
        let board = Board::default();
        assert_eq!(perft(&board, 2), 400);
    }

    #[test]
    fn test_perft_depth_3() {
        let board = Board::default();
        assert_eq!(perft(&board, 3), 8902);
    }

    #[test]
    fn test_kiwipete_perft_depth_1() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let board: Board = fen.parse().unwrap();
        assert_eq!(perft(&board, 1), 48);
    }

    #[test]
    fn test_kiwipete_perft_depth_2() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let board: Board = fen.parse().unwrap();
        assert_eq!(perft(&board, 2), 2039);
    }

    #[test]
    fn test_perft_depth_4() {
        let board = Board::default();
        assert_eq!(perft(&board, 4), 197281);
    }

    #[test]
    fn test_perft_depth_5() {
        let board = Board::default();
        assert_eq!(perft(&board, 5), 4865609);
    }

    #[test]
    fn test_kiwipete_perft_depth_3() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let board: Board = fen.parse().unwrap();
        assert_eq!(perft(&board, 3), 97862);
    }

    #[test]
    fn test_kiwipete_perft_depth_4() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        let board: Board = fen.parse().unwrap();
        assert_eq!(perft(&board, 4), 4085603);
    }
}
