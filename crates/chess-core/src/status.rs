use crate::ChessColor;

/// Status of a single position, computed from the position alone
/// (no history). Game-level draw outcomes that depend on history
/// (repetition counts, claimable rules) are layered on top in later
/// milestones, not represented here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PositionStatus {
    /// Normal play, side to move not in check.
    Ongoing,
    /// Side to move is in check but has at least one legal move.
    Check,
    /// Side to move is checkmated. `winner` is the color of the player
    /// who delivered checkmate (always the side *not* to move).
    Checkmate { winner: ChessColor },
    /// Side to move is not in check and has no legal move.
    Stalemate,
}

impl PositionStatus {
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            PositionStatus::Checkmate { .. } | PositionStatus::Stalemate
        )
    }

    /// The winning color if this status is checkmate, else `None`.
    pub const fn winner(self) -> Option<ChessColor> {
        match self {
            PositionStatus::Checkmate { winner } => Some(winner),
            _ => None,
        }
    }
}
