//! Crate-private conversions between project-owned types and the
//! internal rules engine's types.
//!
//! Nothing in this module is re-exported from the crate root, and no
//! function here is `pub`; these conversions are invisible outside the
//! crate. This is the single place where internal engine types are named
//! for conversion purposes (plus the board's private storage).
//!
//! Standard chess only: no Chess960 rook-file handling. Kingside /
//! queenside rights are reported as booleans derived from the presence
//! of a castling right, never from a rook file.

use cozy_chess::{CastleRights, Color, File, Move, Piece, Rank, Square};

use crate::{ChessColor, ChessMove, ChessPiece, ChessSquare, PromotionPiece};

const FILES: [File; 8] = [
    File::A,
    File::B,
    File::C,
    File::D,
    File::E,
    File::F,
    File::G,
    File::H,
];

const RANKS: [Rank; 8] = [
    Rank::First,
    Rank::Second,
    Rank::Third,
    Rank::Fourth,
    Rank::Fifth,
    Rank::Sixth,
    Rank::Seventh,
    Rank::Eighth,
];

pub(crate) fn color_to_engine(color: ChessColor) -> Color {
    match color {
        ChessColor::White => Color::White,
        ChessColor::Black => Color::Black,
    }
}

pub(crate) fn color_from_engine(color: Color) -> ChessColor {
    match color {
        Color::White => ChessColor::White,
        Color::Black => ChessColor::Black,
    }
}

pub(crate) fn piece_to_engine(piece: ChessPiece) -> Piece {
    match piece {
        ChessPiece::Pawn => Piece::Pawn,
        ChessPiece::Knight => Piece::Knight,
        ChessPiece::Bishop => Piece::Bishop,
        ChessPiece::Rook => Piece::Rook,
        ChessPiece::Queen => Piece::Queen,
        ChessPiece::King => Piece::King,
    }
}

pub(crate) fn piece_from_engine(piece: Piece) -> ChessPiece {
    match piece {
        Piece::Pawn => ChessPiece::Pawn,
        Piece::Knight => ChessPiece::Knight,
        Piece::Bishop => ChessPiece::Bishop,
        Piece::Rook => ChessPiece::Rook,
        Piece::Queen => ChessPiece::Queen,
        Piece::King => ChessPiece::King,
    }
}

pub(crate) fn promotion_to_engine(promotion: PromotionPiece) -> Piece {
    piece_to_engine(promotion.to_chess_piece())
}

pub(crate) fn promotion_from_engine(piece: Piece) -> Option<PromotionPiece> {
    PromotionPiece::from_chess_piece(piece_from_engine(piece))
}

pub(crate) fn square_to_engine(square: ChessSquare) -> Square {
    Square::new(FILES[square.file() as usize], RANKS[square.rank() as usize])
}

pub(crate) fn square_from_engine(square: Square) -> ChessSquare {
    // A cozy-chess Square is always on the 8x8 board by construction.
    ChessSquare::new(square.file() as u8, square.rank() as u8)
        .expect("engine square is always within the board")
}

pub(crate) fn move_to_engine(mv: ChessMove, moving_piece: Option<ChessPiece>) -> Move {
    // The engine encodes castling as "king captures rook" (e1h1), while
    // UCI/public form is the king's destination (e1g1). Only a *king*
    // moving between the back-rank king/rook squares is castling; a
    // queen, rook, or any other piece on e1/e8 that reaches a1/h1/g1/c1
    // is an ordinary move and must pass through untranslated.
    let is_king = matches!(moving_piece, Some(ChessPiece::King));
    let (from, to) = if is_king {
        translate_public_castle(mv.from, mv.to)
    } else {
        (mv.from, mv.to)
    };
    Move {
        from: square_to_engine(from),
        to: square_to_engine(to),
        promotion: mv.promotion.map(promotion_to_engine),
    }
}

pub(crate) fn move_from_engine(mv: Move, piece: Piece) -> Option<ChessMove> {
    // The engine only ever generates legal promotions, but be defensive:
    // an unrepresentable promotion piece must never leak into the API.
    let promotion = match mv.promotion {
        Some(piece) => Some(promotion_from_engine(piece)?),
        None => None,
    };
    // Only the king's engine-form back-rank move (king captures rook)
    // is castling; every other piece's move to those squares is ordinary.
    let (from, to) = if matches!(piece, Piece::King) {
        translate_engine_castle(square_from_engine(mv.from), square_from_engine(mv.to))
    } else {
        (square_from_engine(mv.from), square_from_engine(mv.to))
    };
    Some(ChessMove {
        from,
        to,
        promotion,
    })
}

/// Public UCI castling form (king destination) -> engine form
/// (king captures rook). Non-castling moves pass through unchanged.
fn translate_public_castle(from: ChessSquare, to: ChessSquare) -> (ChessSquare, ChessSquare) {
    // Indices: rank * 8 + file. e1=4, g1=6, c1=2, a1=0, h1=7;
    // e8=60, g8=62, c8=58, a8=56, h8=63.
    let rook_square = match (from.index(), to.index()) {
        (4, 6) => Some(7),    // e1g1 -> e1h1
        (4, 2) => Some(0),    // e1c1 -> e1a1
        (60, 62) => Some(63), // e8g8 -> e8h8
        (60, 58) => Some(56), // e8c8 -> e8a8
        _ => None,
    };
    match rook_square {
        Some(idx) => (
            from,
            ChessSquare::from_index(idx).expect("valid square index"),
        ),
        None => (from, to),
    }
}

/// Engine castling form (king captures rook) -> public UCI form
/// (king destination). Non-castling moves pass through unchanged.
fn translate_engine_castle(from: ChessSquare, to: ChessSquare) -> (ChessSquare, ChessSquare) {
    let dest_square = match (from.index(), to.index()) {
        (4, 7) => Some(6),    // e1h1 -> e1g1
        (4, 0) => Some(2),    // e1a1 -> e1c1
        (60, 63) => Some(62), // e8h8 -> e8g8
        (60, 56) => Some(58), // e8a8 -> e8c8
        _ => None,
    };
    match dest_square {
        Some(idx) => (
            from,
            ChessSquare::from_index(idx).expect("valid square index"),
        ),
        None => (from, to),
    }
}

/// `(kingside, queenside)` rights for one color, as presence booleans.
/// Standard chess: no rook-file interpretation (no Chess960).
pub(crate) fn castle_rights_from_engine(rights: &CastleRights) -> (bool, bool) {
    (rights.short.is_some(), rights.long.is_some())
}
