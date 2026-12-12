/// Project-owned chess piece kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChessPiece {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl ChessPiece {
    /// The promotion piece this piece kind can be promoted to, if any.
    /// Pawns and kings can never be promotion targets.
    pub const fn as_promotion(self) -> Option<PromotionPiece> {
        match self {
            ChessPiece::Knight => Some(PromotionPiece::Knight),
            ChessPiece::Bishop => Some(PromotionPiece::Bishop),
            ChessPiece::Rook => Some(PromotionPiece::Rook),
            ChessPiece::Queen => Some(PromotionPiece::Queen),
            ChessPiece::Pawn | ChessPiece::King => None,
        }
    }
}

/// A piece a pawn may promote to.
///
/// Promotion to a pawn or a king is unrepresentable in this type, so
/// [`crate::ChessMove`]s with invalid promotion pieces cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromotionPiece {
    Knight,
    Bishop,
    Rook,
    Queen,
}

impl PromotionPiece {
    /// The corresponding general piece kind.
    pub const fn to_chess_piece(self) -> ChessPiece {
        match self {
            PromotionPiece::Knight => ChessPiece::Knight,
            PromotionPiece::Bishop => ChessPiece::Bishop,
            PromotionPiece::Rook => ChessPiece::Rook,
            PromotionPiece::Queen => ChessPiece::Queen,
        }
    }

    /// Map a general piece kind to a promotion piece, if it is a legal
    /// promotion target.
    pub const fn from_chess_piece(piece: ChessPiece) -> Option<Self> {
        piece.as_promotion()
    }

    /// Lowercase UCI/FEN promotion letter (`n`, `b`, `r`, `q`).
    pub const fn to_char(self) -> char {
        match self {
            PromotionPiece::Knight => 'n',
            PromotionPiece::Bishop => 'b',
            PromotionPiece::Rook => 'r',
            PromotionPiece::Queen => 'q',
        }
    }

    /// Parse a UCI promotion letter. Only `n`, `b`, `r`, `q` are accepted;
    /// `p` and `k` (and everything else) are rejected.
    pub const fn from_char(c: char) -> Option<Self> {
        match c {
            'n' => Some(PromotionPiece::Knight),
            'b' => Some(PromotionPiece::Bishop),
            'r' => Some(PromotionPiece::Rook),
            'q' => Some(PromotionPiece::Queen),
            _ => None,
        }
    }
}
