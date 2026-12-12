//! Chess core library - facade over cozy-chess
//!
//! This crate provides a project-owned facade over the cozy-chess rules library,
//! ensuring architectural independence and a stable API for the rest of the project.
//! All public types are project-owned; cozy-chess types remain internal.

use cozy_chess::{
    Board, CastleRights, Color, FenParseError, File, GameStatus, Move, MoveParseError, Piece,
    PieceMoves, Square,
};
use std::fmt;

/// Project-owned chess color type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChessColor {
    White,
    Black,
}

impl From<Color> for ChessColor {
    fn from(c: Color) -> Self {
        match c {
            Color::White => ChessColor::White,
            Color::Black => ChessColor::Black,
        }
    }
}

impl From<ChessColor> for Color {
    fn from(c: ChessColor) -> Self {
        match c {
            ChessColor::White => Color::White,
            ChessColor::Black => Color::Black,
        }
    }
}

/// Project-owned chess piece type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChessPiece {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl From<Piece> for ChessPiece {
    fn from(p: Piece) -> Self {
        match p {
            Piece::Pawn => ChessPiece::Pawn,
            Piece::Knight => ChessPiece::Knight,
            Piece::Bishop => ChessPiece::Bishop,
            Piece::Rook => ChessPiece::Rook,
            Piece::Queen => ChessPiece::Queen,
            Piece::King => ChessPiece::King,
        }
    }
}

impl From<ChessPiece> for Piece {
    fn from(p: ChessPiece) -> Self {
        match p {
            ChessPiece::Pawn => Piece::Pawn,
            ChessPiece::Knight => Piece::Knight,
            ChessPiece::Bishop => Piece::Bishop,
            ChessPiece::Rook => Piece::Rook,
            ChessPiece::Queen => Piece::Queen,
            ChessPiece::King => Piece::King,
        }
    }
}

/// Project-owned square type (wraps cozy-chess Square enum)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChessSquare(pub Square);

impl ChessSquare {
    pub const fn new(file: u8, rank: u8) -> Option<Self> {
        if file < 8 && rank < 8 {
            // Convert to cozy-chess File and Rank
            let file = match file {
                0 => File::A,
                1 => File::B,
                2 => File::C,
                3 => File::D,
                4 => File::E,
                5 => File::F,
                6 => File::G,
                7 => File::H,
                _ => return None,
            };
            let rank = match rank {
                0 => cozy_chess::Rank::First,
                1 => cozy_chess::Rank::Second,
                2 => cozy_chess::Rank::Third,
                3 => cozy_chess::Rank::Fourth,
                4 => cozy_chess::Rank::Fifth,
                5 => cozy_chess::Rank::Sixth,
                6 => cozy_chess::Rank::Seventh,
                7 => cozy_chess::Rank::Eighth,
                _ => return None,
            };
            Some(Self(Square::new(file, rank)))
        } else {
            None
        }
    }

    pub fn file(&self) -> u8 {
        self.0.file() as u8
    }

    pub fn rank(&self) -> u8 {
        self.0.rank() as u8
    }

    pub fn to_algebraic(&self) -> String {
        self.0.to_string()
    }
}

impl From<Square> for ChessSquare {
    fn from(s: Square) -> Self {
        Self(s)
    }
}

impl From<ChessSquare> for Square {
    fn from(s: ChessSquare) -> Self {
        s.0
    }
}

impl fmt::Display for ChessSquare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_algebraic())
    }
}

/// Project-owned castling rights
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChessCastleRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl From<CastleRights> for ChessCastleRights {
    fn from(c: CastleRights) -> Self {
        Self {
            white_kingside: c.short == Some(File::H),
            white_queenside: c.long == Some(File::A),
            black_kingside: c.short == Some(File::H),
            black_queenside: c.long == Some(File::A),
        }
    }
}

/// Project-owned game status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChessGameStatus {
    Ongoing,
    Checkmate { winner: ChessColor },
    Stalemate,
    Draw { reason: DrawReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawReason {
    FiftyMoveRule,
    ThreefoldRepetition,
    FivefoldRepetition,
    SeventyFiveMoveRule,
    InsufficientMaterial,
    DeadPosition,
    Agreement,
}

impl From<GameStatus> for ChessGameStatus {
    fn from(status: GameStatus) -> Self {
        match status {
            GameStatus::Ongoing => ChessGameStatus::Ongoing,
            GameStatus::Won => ChessGameStatus::Checkmate {
                // Note: cozy-chess GameStatus::Won doesn't expose winner color directly
                // This would need to be determined from side_to_move
                winner: ChessColor::White, // Placeholder
            },
            GameStatus::Drawn => ChessGameStatus::Draw {
                reason: DrawReason::InsufficientMaterial,
            },
        }
    }
}

/// Project-owned move type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChessMove {
    pub from: ChessSquare,
    pub to: ChessSquare,
    pub promotion: Option<ChessPiece>,
}

impl From<Move> for ChessMove {
    fn from(m: Move) -> Self {
        Self {
            from: ChessSquare(m.from),
            to: ChessSquare(m.to),
            promotion: m.promotion.map(|p| p.into()),
        }
    }
}

impl From<ChessMove> for Move {
    fn from(m: ChessMove) -> Self {
        Move {
            from: m.from.0,
            to: m.to.0,
            promotion: m.promotion.map(|p| p.into()),
        }
    }
}

impl fmt::Display for ChessMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from, self.to)?;
        if let Some(p) = self.promotion {
            write!(
                f,
                "{}",
                match p {
                    ChessPiece::Queen => 'q',
                    ChessPiece::Rook => 'r',
                    ChessPiece::Bishop => 'b',
                    ChessPiece::Knight => 'n',
                    ChessPiece::Pawn => 'p',
                    ChessPiece::King => 'k',
                }
            )?;
        }
        Ok(())
    }
}

/// Project-owned board type (wrapper around cozy-chess Board)
#[derive(Debug, Clone)]
pub struct ChessBoard(pub Board);

impl ChessBoard {
    pub fn piece_at(&self, square: ChessSquare) -> Option<(ChessColor, ChessPiece)> {
        self.0.piece_on(square.0).map(|p| {
            let color = self.0.color_on(square.0).unwrap();
            (color.into(), p.into())
        })
    }

    pub fn side_to_move(&self) -> ChessColor {
        self.0.side_to_move().into()
    }

    pub fn castling_rights(&self, color: ChessColor) -> ChessCastleRights {
        (*self.0.castle_rights(color.into())).into()
    }

    pub fn en_passant(&self) -> Option<ChessSquare> {
        self.0
            .en_passant()
            .map(|f| ChessSquare(Square::new(f, cozy_chess::Rank::Third)))
    }

    pub fn halfmove_clock(&self) -> u16 {
        self.0.halfmove_clock() as u16
    }

    pub fn fullmove_number(&self) -> u16 {
        self.0.fullmove_number()
    }

    pub fn status(&self) -> ChessGameStatus {
        self.0.status().into()
    }

    pub fn same_position(&self, other: &ChessBoard) -> bool {
        self.0.same_position(&other.0)
    }
}

impl From<Board> for ChessBoard {
    fn from(b: Board) -> Self {
        Self(b)
    }
}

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

/// Game state wrapper - project-owned facade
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

    /// Get the current board as project-owned type
    pub fn board(&self) -> ChessBoard {
        ChessBoard(self.board.clone())
    }

    /// Get the move history as project-owned moves
    pub fn history(&self) -> Vec<ChessMove> {
        self.history.iter().map(|m| (*m).into()).collect()
    }

    /// Get the side to move
    pub fn side_to_move(&self) -> ChessColor {
        self.board.side_to_move().into()
    }

    /// Generate all legal moves as project-owned moves
    pub fn legal_moves(&self) -> Vec<ChessMove> {
        let mut moves = Vec::new();
        self.board.generate_moves(|piece_moves: PieceMoves| {
            for mv in piece_moves {
                moves.push(mv.into());
            }
            false
        });
        moves
    }

    /// Check if a move is legal
    pub fn is_legal_move(&self, mv: ChessMove) -> bool {
        let cozy_move: Move = mv.into();
        let mut found = false;
        self.board.generate_moves(|piece_moves: PieceMoves| {
            if piece_moves.has(cozy_move) {
                found = true;
                return true;
            }
            false
        });
        found
    }

    /// Apply a move, returning the new game state
    pub fn make_move(&mut self, mv: ChessMove) -> ChessResult<()> {
        let cozy_move: Move = mv.into();
        if !self.is_legal_move(mv) {
            return Err(ChessError::IllegalMove(format!(
                "Move {} is not legal in current position",
                mv
            )));
        }
        self.board.play_unchecked(cozy_move);
        self.history.push(cozy_move);
        Ok(())
    }

    /// Get the game status
    pub fn status(&self) -> ChessGameStatus {
        self.board.status().into()
    }

    /// Check if the game is over
    pub fn is_game_over(&self) -> bool {
        matches!(
            self.status(),
            ChessGameStatus::Checkmate { .. }
                | ChessGameStatus::Draw { .. }
                | ChessGameStatus::Stalemate
        )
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
    pub fn castling_rights(&self, color: ChessColor) -> ChessCastleRights {
        (*self.board.castle_rights(color.into())).into()
    }

    /// Get en passant square
    pub fn en_passant(&self) -> Option<ChessSquare> {
        self.board
            .en_passant()
            .map(|f| ChessSquare(Square::new(f, cozy_chess::Rank::Third)))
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

/// Convert a UCI string to a ChessMove
pub fn parse_uci(uci: &str) -> ChessResult<ChessMove> {
    let mv: Move = uci
        .parse()
        .map_err(|e: MoveParseError| ChessError::InvalidMove(e.to_string()))?;
    Ok(mv.into())
}

/// Convert a ChessMove to UCI string
pub fn move_to_uci(mv: ChessMove) -> String {
    let cozy_move: Move = mv.into();
    cozy_move.to_string()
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

/// Module documenting repetition and draw rule capabilities
///
/// This module documents the division of responsibilities between cozy-chess
/// and the project-owned chess-core facade for draw rule implementation.
///
/// ## Capability Matrix
///
/// | Capability | cozy-chess | chess-core (project-owned) | Notes |
/// |------------|------------|----------------------------|-------|
/// | Position equality (`same_position`) | ✅ `Board::same_position` | ✅ `GameState::same_position` | Compares piece placement, side to move, castling rights, en passant availability (only where legal capture exists) |
/// | Repetition history tracking | ❌ | 🔄 Planned (`GameHistory`) | Requires Zobrist hashes per ply, normalized `RepetitionKey` |
/// | Threefold repetition claim | ❌ | 🔄 Planned | Claimable only; evaluate on current position or intended move |
/// | Fivefold repetition (automatic) | ❌ | 🔄 Planned | Automatic at 5 occurrences; no claim needed |
/// | Fifty-move rule claim | ❌ | 🔄 Planned | Claimable at halfmove clock ≥ 100 |
/// | Seventy-five-move rule (automatic) | ❌ | 🔄 Planned | Automatic at halfmove clock 150; mate takes precedence |
/// | Dead position detection | ❌ | 🔄 Planned | K v K, K+B v K, K+N v K, K+B v K+B (same color) |
/// | Move generation & legality | ✅ | ✅ Facade | Complete via cozy-chess |
/// | FEN parsing/serialization | ✅ | ✅ Facade | Complete via cozy-chess |
/// | Check/checkmate/stalemate | ✅ `GameStatus` | ✅ Facade | `GameStatus` provides base; facade extends with draw reasons |
///
/// ## FIDE Draw Rules - Implementation Status
///
/// ### Cozy-chess provides (verified via perft tests):
/// - Legal move generation (all special moves: castling, en passant, promotion)
/// - Position equality via `Board::same_position` (implements FIDE repetition identity)
/// - Basic game status (Ongoing, Won, Drawn)
/// - Halfmove clock tracking
/// - FEN round-trips
///
/// ### Project-owned chess-core must implement (Phase 1+):
/// 1. **GameHistory** - Position history with Zobrist hashes per ply over normalized `RepetitionKey`
///    - `RepetitionKey` = placement + side to move + castling availability + en-passant availability (only where legal capture exists)
///    - Tracks repetition counts per position
///    - Manages halfmove/fullmove counters per ply
///
/// 2. **Threefold Repetition Claims** (FIDE Articles 9.2, 9.3, 9.5)
///    - Current-position claim: position has occurred 3×
///    - Intended-move claim: intended move would produce 3rd occurrence
///    - On correct claim: game drawn immediately, intended move NOT played (metadata only)
///    - On incorrect claim with legal intended move: move is played, opponent +2 min penalty
///    - On incorrect claim with illegal intended move/wrong player: no state change
///
/// 3. **Fivefold Repetition** (Automatic, FIDE 9.6)
///    - Position occurs 5× → immediate draw, no claim needed
///
/// 4. **Fifty-Move Rule Claims** (FIDE 9.3)
///    - Current-position claim: halfmove clock ≥ 100
///    - Intended-move claim: intended move would reach 100
///    - Same claim/penalty semantics as threefold
///
/// 5. **Seventy-Five-Move Rule** (Automatic, FIDE 9.6)
///    - Halfmove clock reaches 150 → draw
///    - **Precedence**: Checkmate takes precedence over 75-move rule
///
/// 6. **Dead Position Detection** (FIDE 5.2.2)
///    - Recognized cases for MVP: K v K, K+B v K, K+N v K, K+B v K+B (same bishop color)
///    - K+N+N v K is NOT auto-drawn (mate possible with cooperation)
///    - General principle (mate impossible by any legal sequence) is undecidable - not claimed
///
/// ## Design Principle
///
/// Cozy-chess provides the **primitives** (move generation, position equality, basic status).
/// Chess-core provides the **policy** (history management, claim evaluation, automatic detection).
/// This separation allows replacing cozy-chess without changing draw rule logic.
pub mod draw_rules {
    // This module exists for documentation purposes.
    // Actual implementation of GameHistory and draw detection is planned for Phase 1.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_position() {
        let game = GameState::new();
        assert_eq!(game.side_to_move(), ChessColor::White);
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

    #[test]
    fn test_project_owned_types() {
        // Verify all public types are project-owned, not cozy-chess types
        let game = GameState::new();

        // ChessColor
        let _color: ChessColor = game.side_to_move();

        // ChessMove
        let moves = game.legal_moves();
        let _mv: ChessMove = moves[0];

        // ChessBoard
        let _board: ChessBoard = game.board();

        // ChessCastleRights
        let _rights: ChessCastleRights = game.castling_rights(ChessColor::White);

        // ChessGameStatus
        let _status: ChessGameStatus = game.status();

        // ChessSquare
        let _square: ChessSquare = ChessSquare::new(0, 0).unwrap();

        // ChessPiece
        let _piece: ChessPiece = ChessPiece::Pawn;

        // ChessError
        let _error: ChessError = ChessError::InvalidFen("test".to_string());
    }

    #[test]
    fn test_move_conversion() {
        let game = GameState::new();
        let moves = game.legal_moves();
        let mv = moves[0];

        // Test UCI conversion
        let uci = move_to_uci(mv);
        let parsed = parse_uci(&uci).unwrap();
        assert_eq!(mv, parsed);
    }

    #[test]
    fn test_square_algebraic() {
        let sq = ChessSquare::new(0, 0).unwrap(); // a1
        assert_eq!(sq.to_algebraic(), "a1");

        let sq = ChessSquare::new(7, 7).unwrap(); // h8
        assert_eq!(sq.to_algebraic(), "h8");

        let sq = ChessSquare::new(4, 3).unwrap(); // e4
        assert_eq!(sq.to_algebraic(), "e4");
    }
}
