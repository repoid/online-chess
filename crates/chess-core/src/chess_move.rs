use crate::{ChessError, ChessResult, ChessSquare, PromotionPiece};
use std::fmt;

/// Project-owned move (Long Algebraic / UCI form).
///
/// `promotion` is typed with [`PromotionPiece`], so a pawn promotion to
/// a pawn or king is unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChessMove {
    pub from: ChessSquare,
    pub to: ChessSquare,
    pub promotion: Option<PromotionPiece>,
}

impl ChessMove {
    pub const fn new(
        from: ChessSquare,
        to: ChessSquare,
        promotion: Option<PromotionPiece>,
    ) -> Self {
        Self {
            from,
            to,
            promotion,
        }
    }

    /// Parse a UCI move such as `"e2e4"` or `"e7e8q"`.
    ///
    /// This validates syntax only; legality depends on the position.
    /// Promotion letters `p` and `k` are rejected.
    pub fn parse_uci(uci: &str) -> ChessResult<Self> {
        let invalid = |reason: String| ChessError::InvalidUci(format!("{reason} in `{uci}`"));
        let bytes = uci.as_bytes();
        if bytes.len() != 4 && bytes.len() != 5 {
            return Err(invalid("expected 4 or 5 characters".to_string()));
        }
        let from = ChessSquare::parse(&uci[0..2])
            .ok_or_else(|| invalid("invalid from-square".to_string()))?;
        let to = ChessSquare::parse(&uci[2..4])
            .ok_or_else(|| invalid("invalid to-square".to_string()))?;
        let promotion =
            if bytes.len() == 5 {
                Some(PromotionPiece::from_char(bytes[4] as char).ok_or_else(|| {
                    invalid("invalid promotion piece (expected n/b/r/q)".to_string())
                })?)
            } else {
                None
            };
        Ok(Self {
            from,
            to,
            promotion,
        })
    }

    /// Format this move in UCI form, e.g. `"e2e4"` or `"e7e8q"`.
    pub fn to_uci_string(self) -> String {
        match self.promotion {
            Some(p) => format!("{}{}{}", self.from, self.to, p.to_char()),
            None => format!("{}{}", self.from, self.to),
        }
    }
}

impl fmt::Display for ChessMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_uci_string())
    }
}
