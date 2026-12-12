use std::fmt;

/// Project-owned square, stored as a project-owned `u8` index
/// (`rank * 8 + file`, file/rank 0-based from a1). The storage type is
/// deliberately not the internal engine's square type.
///
/// Standard chess only: indices 0..64.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChessSquare(u8);

impl ChessSquare {
    /// Create a square from 0-based file (0 = a) and rank (0 = rank 1).
    /// Returns `None` if either coordinate is outside 0..8.
    pub const fn new(file: u8, rank: u8) -> Option<Self> {
        if file < 8 && rank < 8 {
            Some(ChessSquare(rank * 8 + file))
        } else {
            None
        }
    }

    pub(crate) const fn from_index(index: u8) -> Option<Self> {
        if index < 64 {
            Some(ChessSquare(index))
        } else {
            None
        }
    }

    pub(crate) const fn index(self) -> u8 {
        self.0
    }

    /// File coordinate, 0-based (0 = a-file).
    pub const fn file(self) -> u8 {
        self.0 % 8
    }

    /// Rank coordinate, 0-based (0 = first rank).
    pub const fn rank(self) -> u8 {
        self.0 / 8
    }

    /// Algebraic name, e.g. `"e4"`.
    pub fn to_algebraic(self) -> String {
        let mut s = String::with_capacity(2);
        s.push((b'a' + self.file()) as char);
        s.push((b'1' + self.rank()) as char);
        s
    }

    /// Parse an algebraic square such as `"e4"`. Lowercase file only;
    /// anything else returns `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let bytes = s.as_bytes();
        if bytes.len() != 2 {
            return None;
        }
        let (file, rank) = (bytes[0], bytes[1]);
        if !(b'a'..=b'h').contains(&file) || !(b'1'..=b'8').contains(&rank) {
            return None;
        }
        ChessSquare::new(file - b'a', rank - b'1')
    }
}

impl fmt::Display for ChessSquare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_algebraic())
    }
}
