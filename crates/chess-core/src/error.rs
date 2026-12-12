use crate::ChessMove;
use std::fmt;

/// Errors returned by chess-core operations. Invalid input always
/// produces one of these errors; the library never panics on bad input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChessError {
    /// The FEN string could not be parsed or is unsupported
    /// (standard chess only; Chess960/Shredder-FEN castling is rejected).
    InvalidFen(String),
    /// The UCI move string is syntactically invalid.
    InvalidUci(String),
    /// The SAN string is syntactically invalid or ambiguous (added in M4).
    InvalidSan(String),
    /// The move is syntactically fine but illegal in the position.
    IllegalMove(ChessMove),
    /// The game is already over (checkmate or stalemate); no move can be applied.
    GameAlreadyOver,
}

impl fmt::Display for ChessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChessError::InvalidFen(s) => write!(f, "Invalid FEN: {s}"),
            ChessError::InvalidUci(s) => write!(f, "Invalid UCI move: {s}"),
            ChessError::InvalidSan(s) => write!(f, "Invalid SAN move: {s}"),
            ChessError::IllegalMove(mv) => write!(f, "Illegal move: {mv}"),
            ChessError::GameAlreadyOver => write!(f, "Game is already over"),
        }
    }
}

impl std::error::Error for ChessError {}

/// Result type for chess-core operations.
pub type ChessResult<T> = Result<T, ChessError>;
