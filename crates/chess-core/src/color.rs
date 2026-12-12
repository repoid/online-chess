/// Project-owned chess color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChessColor {
    #[default]
    White,
    Black,
}

impl ChessColor {
    /// The opposing color.
    pub const fn opposite(self) -> Self {
        match self {
            ChessColor::White => ChessColor::Black,
            ChessColor::Black => ChessColor::White,
        }
    }

    /// FEN side-to-move letter (`w` / `b`).
    pub const fn to_char(self) -> char {
        match self {
            ChessColor::White => 'w',
            ChessColor::Black => 'b',
        }
    }
}
