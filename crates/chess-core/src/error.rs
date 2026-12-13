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
    /// The SAN string is malformed (including a wrong capture marker,
    /// promotion suffix, or check/checkmate suffix), ambiguous (more
    /// than one legal move matches), or matches no legal move in the
    /// position. See [`crate::ChessBoard::parse_san`].
    InvalidSan(String),
    /// The move is syntactically fine but illegal in the position.
    IllegalMove(ChessMove),
    /// A move failed during history reconstruction. `ply` is the index
    /// of the ply the move was attempted from, i.e. the number of moves
    /// already successfully applied (applying the first move of a
    /// sequence therefore reports `ply == 0`).
    IllegalMoveAtPly { ply: usize, mv: ChessMove },
    /// A stored history is internally inconsistent: a stored
    /// [`crate::RepetitionKey`] disagrees with its position snapshot,
    /// replaying the stored move sequence does not reproduce a stored
    /// snapshot, the stored occurrence counts disagree with a recount,
    /// or the snapshot/key/move sequences have inconsistent lengths.
    /// `ply` is the index of the first inconsistent position in the
    /// history (ply 0 is the initial position).
    HistoryMismatch { ply: usize, reason: String },
    /// The game is already over (checkmate, stalemate, dead position,
    /// an automatic fivefold/75-move draw, or a granted draw claim);
    /// no move can be applied.
    GameAlreadyOver,
}

impl fmt::Display for ChessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChessError::InvalidFen(s) => write!(f, "Invalid FEN: {s}"),
            ChessError::InvalidUci(s) => write!(f, "Invalid UCI move: {s}"),
            ChessError::InvalidSan(s) => write!(f, "Invalid SAN move: {s}"),
            ChessError::IllegalMove(mv) => write!(f, "Illegal move: {mv}"),
            ChessError::IllegalMoveAtPly { ply, mv } => {
                write!(f, "Illegal move at ply {ply}: {mv}")
            }
            ChessError::HistoryMismatch { ply, reason } => {
                write!(f, "History mismatch at ply {ply}: {reason}")
            }
            ChessError::GameAlreadyOver => write!(f, "Game is already over"),
        }
    }
}

impl std::error::Error for ChessError {}

/// Result type for chess-core operations.
pub type ChessResult<T> = Result<T, ChessError>;
