use crate::ChessColor;

/// Status of a single position, computed from the position alone
/// (no history). Game-level draw outcomes that depend on history
/// (repetition counts, claimable rules) are layered on top by
/// [`ChessGameStatus`], not represented here. The one exception is
/// [`PositionStatus::DeadPosition`]: dead material is a property of
/// the single current position, so it is reported at this level too.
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
    /// No legal sequence of moves can ever lead to checkmate from this
    /// material. Only the four approved recognized cases are detected
    /// (see [`crate::ChessBoard::is_dead_position`]); this is **not**
    /// complete FIDE dead-position detection.
    DeadPosition,
}

impl PositionStatus {
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            PositionStatus::Checkmate { .. }
                | PositionStatus::Stalemate
                | PositionStatus::DeadPosition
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

/// Why a game ended in a draw.
///
/// Automatic reasons end the game with no claim:
/// [`DrawReason::DeadPosition`], [`DrawReason::FivefoldRepetition`],
/// [`DrawReason::SeventyFiveMove`]. Claim reasons end the game only
/// through a successful draw claim (see
/// [`crate::DrawClaimEvaluation::Granted`]):
/// [`DrawReason::ThreefoldRepetitionClaim`] and
/// [`DrawReason::FiftyMoveClaim`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawReason {
    /// Dead position (one of the four approved recognized cases only;
    /// not complete FIDE dead-position detection). Automatic.
    DeadPosition,
    /// The same position occurred for the fifth time. Automatic.
    FivefoldRepetition,
    /// 150 halfmoves without a pawn move or capture. Automatic.
    /// Checkmate delivered by the 150th halfmove takes precedence.
    SeventyFiveMove,
    /// Threefold repetition, by successful claim. Claimable only.
    ThreefoldRepetitionClaim,
    /// Fifty-move rule (100 halfmoves without a pawn move or
    /// capture), by successful claim. Claimable only.
    FiftyMoveClaim,
}

/// Domain-level status of a whole game, including history-dependent
/// outcomes. Produced from a [`crate::GameHistory`] by
/// `GameHistory::game_status`.
///
/// Claimable draw conditions (threefold repetition, fifty-move rule)
/// are **not** terminal status: while only a claimable condition
/// holds, the status stays [`ChessGameStatus::Ongoing`] or
/// [`ChessGameStatus::Check`] and the availability is reported
/// separately by `GameHistory::claimable_draws`.
///
/// Explicit precedence policy (highest first):
///
/// 1. Checkmate (including checkmate delivered on the 150th halfmove,
///    which beats the seventy-five-move automatic draw).
/// 2. Stalemate, then dead position (both single-position facts,
///    already terminal in [`PositionStatus`]).
/// 3. Automatic history draws: fivefold repetition, then the
///    seventy-five-move rule.
/// 4. A previously granted draw claim recorded on the history.
/// 5. Claimable-draw availability (non-terminal; see
///    `GameHistory::claimable_draws`).
/// 6. Ongoing game ([`ChessGameStatus::Ongoing`] /
///    [`ChessGameStatus::Check`]).
///
/// In practice a recorded claim is checked first when computing the
/// status of a history whose claim was granted, because no further
/// moves can be recorded after a granted claim; the ordering above
/// describes precedence between conditions that could otherwise
/// compete for the same position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChessGameStatus {
    /// Game in progress, side to move not in check, no terminal or
    /// automatic condition reached. A claimable draw may still be
    /// available (see `GameHistory::claimable_draws`).
    Ongoing,
    /// Game in progress, side to move in check.
    Check,
    /// Side to move is checkmated; `winner` delivered checkmate.
    Checkmate { winner: ChessColor },
    /// Side to move is stalemated.
    Stalemate,
    /// The game is drawn for `reason`.
    Draw { reason: DrawReason },
}

impl ChessGameStatus {
    /// Whether the game has ended (checkmate, stalemate, or any draw,
    /// automatic or claimed). Claimable conditions are not terminal.
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            ChessGameStatus::Checkmate { .. }
                | ChessGameStatus::Stalemate
                | ChessGameStatus::Draw { .. }
        )
    }

    /// The winning color if this status is checkmate, else `None`.
    pub const fn winner(self) -> Option<ChessColor> {
        match self {
            ChessGameStatus::Checkmate { winner } => Some(winner),
            _ => None,
        }
    }

    /// The draw reason if this status is a draw, else `None`.
    pub const fn draw_reason(self) -> Option<DrawReason> {
        match self {
            ChessGameStatus::Draw { reason } => Some(reason),
            _ => None,
        }
    }
}
