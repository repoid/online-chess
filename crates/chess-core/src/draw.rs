//! Game termination, automatic draws, and draw claims.
//!
//! This module owns the domain-level termination policy layered on
//! top of [`crate::GameHistory`]:
//!
//! * [`crate::ChessGameStatus`] computation with an explicit
//!   precedence policy (checkmate, then stalemate/dead position,
//!   then automatic fivefold/75-move draws, then a recorded granted
//!   claim — see the [`crate::ChessGameStatus`] documentation),
//! * pure draw-claim evaluation ([`GameHistory::evaluate_draw_claim`],
//!   takes `&self`, never mutates), and
//! * the mutating claim transition
//!   ([`GameHistory::apply_draw_claim`]).
//!
//! Clock penalties are **not** chess-core business: a failed claim
//! reports only a [`PenaltyDue`] signal (the beneficiary color). How
//! much time, if any, is deducted is decided by the future game
//! server, outside this crate (no clocks live here).
//!
//! # Intended-move claims (FIDE semantics)
//!
//! A player to move may claim a draw either on the current position
//! or by declaring an intended move that reaches a claimable
//! position. The intended move is evaluated on a temporary copy:
//!
//! * **Granted:** the game ends as a draw immediately. The intended
//!   move is *not* played: it is not applied to the authoritative
//!   board and not appended to the move history. It is recorded
//!   only as claim metadata ([`ClaimedDraw::intended_move`]). A
//!   granted intended-move claim draws even if the intended move
//!   would have checkmated the opponent, because the move is never
//!   played. [`DrawClaimEvaluation::Granted`] is a distinct outcome
//!   from any move having been played, so callers cannot mistake a
//!   granted claim for a move.
//! * **Failed with a legal intended move:** the claim fails, a
//!   [`PenaltyDue`] is reported for the opponent, and
//!   [`GameHistory::apply_draw_claim`] applies exactly that one move
//!   through the normal validated path (so mate/stalemate/automatic
//!   draws resulting from the played move then take effect).
//!   Pure evaluation never applies it; the move is played only by
//!   the mutating operation.
//! * **Failed on the current position:** nothing is played, nothing
//!   mutates; only the [`PenaltyDue`] signal is returned.
//! * **Inadmissible** (wrong player to claim, illegal intended move,
//!   or the game is already over): the operation is rejected with
//!   no mutation of board or history.
//!
//! Current-position claims are likewise evaluated against the
//! recorded history as-is, without applying any move.

use crate::{
    ChessColor, ChessGameStatus, ChessMove, ChessResult, DrawReason, GameHistory, PositionStatus,
    RepetitionKey,
};
use std::collections::HashSet;

/// A claimable draw rule. Both rules are claimable only; the
/// corresponding automatic counterparts are fivefold repetition and
/// the seventy-five-move rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawClaimRule {
    /// Threefold repetition: claimable when the current (or intended)
    /// position has occurred at least three times in the history.
    ThreefoldRepetition,
    /// Fifty-move rule: claimable at 100 halfmoves without a pawn
    /// move or capture.
    FiftyMove,
}

impl DrawClaimRule {
    /// The [`DrawReason`] recorded when a claim under this rule is
    /// granted.
    pub const fn reason(self) -> DrawReason {
        match self {
            DrawClaimRule::ThreefoldRepetition => DrawReason::ThreefoldRepetitionClaim,
            DrawClaimRule::FiftyMove => DrawReason::FiftyMoveClaim,
        }
    }
}

/// Signal that a clock penalty is due to the opponent of a player
/// whose draw claim failed. Chess-core records *that* a penalty is
/// due and *to whom*; the amount and its application belong to the
/// game server's clock layer, which does not exist in this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PenaltyDue {
    /// The color that benefits from the penalty (the claimer's
    /// opponent).
    pub beneficiary: ChessColor,
}

/// Why a draw claim was inadmissible (rejected with no mutation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaimInadmissibleReason {
    /// The claimant is not the side to move. Only the player to move
    /// may claim, on the current position or with a declared intended
    /// move.
    NotToMove,
    /// The declared intended move is not legal in the current
    /// position.
    IllegalIntendedMove,
    /// The game is already over (checkmate, stalemate, dead position,
    /// an automatic draw, or a previously granted claim).
    GameAlreadyOver,
}

/// Outcome of evaluating (or applying) a draw claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawClaimEvaluation {
    /// The claim succeeds and the game is drawn under `rule`.
    ///
    /// When `intended_move` is `Some`, the intended move was
    /// evaluated on a temporary copy only: it has **not** been played
    /// on the authoritative board and does **not** appear in the move
    /// history. It is claim metadata only.
    Granted {
        rule: DrawClaimRule,
        intended_move: Option<ChessMove>,
    },
    /// A current-position claim fails: no moves were played, the
    /// history is unchanged, and a clock penalty is due to the
    /// opponent (amount decided outside chess-core).
    FailedCurrentPosition {
        rule: DrawClaimRule,
        penalty_due: PenaltyDue,
    },
    /// An intended-move claim fails, but the intended move is legal:
    /// the move must be played on the normal path (and is played by
    /// `apply_draw_claim`). Pure evaluation reports the status the
    /// played move would produce in
    /// `status_after_intended_move` without mutating anything.
    FailedIntendedMoveLegal {
        rule: DrawClaimRule,
        intended_move: ChessMove,
        penalty_due: PenaltyDue,
        status_after_intended_move: ChessGameStatus,
    },
    /// The claim is rejected outright; board and history are
    /// unchanged.
    Inadmissible { reason: ClaimInadmissibleReason },
}

impl DrawClaimEvaluation {
    /// Whether the claim was granted (the game is drawn).
    pub const fn is_granted(self) -> bool {
        matches!(self, DrawClaimEvaluation::Granted { .. })
    }

    /// The penalty signal, present exactly for the two failed-claim
    /// outcomes. Granted and inadmissible claims carry no penalty.
    pub const fn penalty_due(self) -> Option<PenaltyDue> {
        match self {
            DrawClaimEvaluation::FailedCurrentPosition { penalty_due, .. }
            | DrawClaimEvaluation::FailedIntendedMoveLegal { penalty_due, .. } => Some(penalty_due),
            DrawClaimEvaluation::Granted { .. } | DrawClaimEvaluation::Inadmissible { .. } => None,
        }
    }

    /// The intended move attached to this outcome, if any. For
    /// [`DrawClaimEvaluation::Granted`] this move was recorded as
    /// metadata only and was not played.
    pub const fn intended_move(self) -> Option<ChessMove> {
        match self {
            DrawClaimEvaluation::Granted { intended_move, .. } => intended_move,
            DrawClaimEvaluation::FailedIntendedMoveLegal { intended_move, .. } => {
                Some(intended_move)
            }
            DrawClaimEvaluation::FailedCurrentPosition { .. }
            | DrawClaimEvaluation::Inadmissible { .. } => None,
        }
    }
}

/// Record of a granted draw claim latched onto a [`GameHistory`].
///
/// This is terminal claim metadata only. In particular, when
/// `intended_move` is `Some`, that move was never played: it does
/// not appear in [`GameHistory::moves`], and the history's current
/// position is the position the claim was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaimedDraw {
    reason: DrawReason,
    claimer: ChessColor,
    intended_move: Option<ChessMove>,
    ply: usize,
}

impl ClaimedDraw {
    pub(crate) const fn new(
        reason: DrawReason,
        claimer: ChessColor,
        intended_move: Option<ChessMove>,
        ply: usize,
    ) -> Self {
        Self {
            reason,
            claimer,
            intended_move,
            ply,
        }
    }

    /// The reason the game was drawn by claim.
    pub const fn reason(&self) -> DrawReason {
        self.reason
    }

    /// The color that made the successful claim.
    pub const fn claimer(&self) -> ChessColor {
        self.claimer
    }

    /// The intended move declared with the claim, if the claim was
    /// made with one. Recorded as metadata only; it was not played.
    pub const fn intended_move(&self) -> Option<ChessMove> {
        self.intended_move
    }

    /// The ply the claim was granted at (number of moves played
    /// before the claim). No moves are recorded after it.
    pub const fn ply(&self) -> usize {
        self.ply
    }
}

/// Whether `rule`'s claim condition holds for a target position with
/// occurrence `count` in the (actual or simulated) history and
/// halfmove clock `halfmove`.
fn claim_condition_met(rule: DrawClaimRule, count: usize, halfmove: u32) -> bool {
    match rule {
        DrawClaimRule::ThreefoldRepetition => count >= 3,
        DrawClaimRule::FiftyMove => halfmove >= 100,
    }
}

impl GameHistory {
    /// The domain-level status of this game, with the precedence
    /// policy documented on [`ChessGameStatus`]:
    ///
    /// 1. checkmate (including mate on the 150th halfmove, beating
    ///    the seventy-five-move draw),
    /// 2. stalemate, then dead position,
    /// 3. automatic draws: fivefold repetition, then seventy-five
    ///    halfmoves without a pawn move or capture,
    /// 4. a previously granted claim latched on this history,
    /// 5. claimable-draw availability (non-terminal; reported by
    ///    [`GameHistory::claimable_draws`], never as status),
    /// 6. ongoing / check.
    ///
    /// Repetition counts span only this history: for a FEN-initialized
    /// history the supplied position is the first known occurrence
    /// (see the FEN history boundary on [`GameHistory`]). The halfmove
    /// clock is the board-owned uncapped counter carried by the
    /// snapshots, seeded by the initial FEN when applicable.
    pub fn game_status(&self) -> ChessGameStatus {
        // A granted claim is latched terminal metadata: no moves can
        // be recorded after it (apply_move rejects them), so it
        // describes the end of this history exactly.
        if let Some(claimed) = self.claimed_draw() {
            return ChessGameStatus::Draw {
                reason: claimed.reason(),
            };
        }

        let position = self.current_position().position_status();
        match position {
            // 1. Checkmate beats every automatic draw, including the
            // seventy-five-move rule when mate lands on the 150th
            // halfmove.
            PositionStatus::Checkmate { winner } => {
                return ChessGameStatus::Checkmate { winner };
            }
            // 2. Other single-position terminal facts.
            PositionStatus::Stalemate => return ChessGameStatus::Stalemate,
            PositionStatus::DeadPosition => {
                return ChessGameStatus::Draw {
                    reason: DrawReason::DeadPosition,
                };
            }
            PositionStatus::Check | PositionStatus::Ongoing => {}
        }

        // 3a. Fivefold repetition (automatic): any key that has
        // occurred five times in this history.
        let mut seen: HashSet<RepetitionKey> = HashSet::new();
        for key in self.repetition_keys() {
            if seen.insert(*key) && self.count_of(key) >= 5 {
                return ChessGameStatus::Draw {
                    reason: DrawReason::FivefoldRepetition,
                };
            }
        }

        // 3b. Seventy-five-move rule (automatic): any snapshot whose
        // uncapped halfmove clock reached 150. A snapshot that was
        // itself checkmate is skipped here because mate already won
        // above at that ply (it can only be the current snapshot in a
        // history built through apply_move, handled by tier 1).
        for snapshot in self.positions() {
            if snapshot.halfmove_clock() >= 150
                && !matches!(snapshot.position_status(), PositionStatus::Checkmate { .. })
            {
                return ChessGameStatus::Draw {
                    reason: DrawReason::SeventyFiveMove,
                };
            }
        }

        // 5/6. Claimable conditions never appear as status; the game
        // is simply ongoing (possibly in check) until claimed.
        match position {
            PositionStatus::Check => ChessGameStatus::Check,
            _ => ChessGameStatus::Ongoing,
        }
    }

    /// Draw rules currently claimable by the side to move on the
    /// current position, in deterministic order (threefold, then
    /// fifty-move). Empty when the game is already terminal or when
    /// no claimable condition holds. Intended-move claims are not
    /// listed here; they are evaluated by
    /// [`GameHistory::evaluate_draw_claim`] with an intended move.
    pub fn claimable_draws(&self) -> Vec<DrawClaimRule> {
        if self.game_status().is_terminal() {
            return Vec::new();
        }
        let mut draws = Vec::new();
        if claim_condition_met(
            DrawClaimRule::ThreefoldRepetition,
            self.repetitions_of_current(),
            self.current_position().halfmove_clock(),
        ) {
            draws.push(DrawClaimRule::ThreefoldRepetition);
        }
        if claim_condition_met(
            DrawClaimRule::FiftyMove,
            self.repetitions_of_current(),
            self.current_position().halfmove_clock(),
        ) {
            draws.push(DrawClaimRule::FiftyMove);
        }
        draws
    }

    /// The granted claim latched on this history, if the game was
    /// ended by a successful [`GameHistory::apply_draw_claim`].
    pub fn claimed_draw(&self) -> Option<ClaimedDraw> {
        self.claimed_draw
    }

    /// Purely evaluate a draw claim by `claimer` under `rule`,
    /// optionally declaring an intended move. Never mutates this
    /// history in any outcome.
    ///
    /// * Only the side to move may claim
    ///   ([`ClaimInadmissibleReason::NotToMove`]).
    /// * A claim on a terminal game is inadmissible
    ///   ([`ClaimInadmissibleReason::GameAlreadyOver`]); this covers
    ///   repeated claims after a granted claim and claims after
    ///   checkmate/stalemate/dead/automatic draws. (Terminal checks
    ///   run before the side-to-move check, so on a finished game
    ///   the reason is always `GameAlreadyOver`.)
    /// * The claim is judged on its target position: the current
    ///   position, or the position after the intended move played
    ///   on a temporary copy. An intended move that is illegal in
    ///   the current position makes the claim
    ///   [`ClaimInadmissibleReason::IllegalIntendedMove`].
    /// * Target repetition counts include this history only (FEN
    ///   boundary: occurrences before a FEN-supplied initial
    ///   position are unknown and never counted).
    /// * A granted intended-move claim is a draw even if the
    ///   intended move would have checkmated: the move is simulated,
    ///   never played here.
    pub fn evaluate_draw_claim(
        &self,
        claimer: ChessColor,
        rule: DrawClaimRule,
        intended: Option<ChessMove>,
    ) -> DrawClaimEvaluation {
        if self.game_status().is_terminal() {
            return DrawClaimEvaluation::Inadmissible {
                reason: ClaimInadmissibleReason::GameAlreadyOver,
            };
        }
        if claimer != self.current_position().side_to_move() {
            return DrawClaimEvaluation::Inadmissible {
                reason: ClaimInadmissibleReason::NotToMove,
            };
        }
        let penalty_due = PenaltyDue {
            beneficiary: claimer.opposite(),
        };

        match intended {
            None => {
                let met = claim_condition_met(
                    rule,
                    self.repetitions_of_current(),
                    self.current_position().halfmove_clock(),
                );
                if met {
                    DrawClaimEvaluation::Granted {
                        rule,
                        intended_move: None,
                    }
                } else {
                    DrawClaimEvaluation::FailedCurrentPosition { rule, penalty_due }
                }
            }
            Some(mv) => {
                let current = self.current_position();
                if !current.is_legal_move(mv) {
                    return DrawClaimEvaluation::Inadmissible {
                        reason: ClaimInadmissibleReason::IllegalIntendedMove,
                    };
                }
                // Simulate on a temporary copy; never touch `self`.
                let next = current.apply(mv).expect("legality checked above");
                let target_count = self.count_of(&next.repetition_key()) + 1;
                if claim_condition_met(rule, target_count, next.halfmove_clock()) {
                    DrawClaimEvaluation::Granted {
                        rule,
                        intended_move: Some(mv),
                    }
                } else {
                    let mut simulated = self.clone();
                    simulated
                        .apply_move(mv)
                        .expect("legality checked above; game not terminal");
                    DrawClaimEvaluation::FailedIntendedMoveLegal {
                        rule,
                        intended_move: mv,
                        penalty_due,
                        status_after_intended_move: simulated.game_status(),
                    }
                }
            }
        }
    }

    /// Evaluate a draw claim (see [`GameHistory::evaluate_draw_claim`])
    /// and perform its domain transition:
    ///
    /// * **Granted:** latch a [`ClaimedDraw`] (the intended move, if
    ///   any, is recorded as metadata only and is *not* played), so
    ///   [`GameHistory::game_status`] becomes the claimed draw and no
    ///   further moves can be applied.
    /// * **FailedCurrentPosition:** no mutation; the returned
    ///   evaluation carries the [`PenaltyDue`] signal.
    /// * **FailedIntendedMoveLegal:** apply exactly the intended move
    ///   through the normal validated path — board, history, counts,
    ///   and any resulting terminal status (mate/stalemate/automatic
    ///   draw) update as for an ordinary played move — and return
    ///   the evaluation with its penalty signal.
    /// * **Inadmissible:** no mutation.
    ///
    /// The returned evaluation is the same value pure evaluation
    /// produces for the same arguments, except that the history has
    /// been transitioned as described above.
    pub fn apply_draw_claim(
        &mut self,
        claimer: ChessColor,
        rule: DrawClaimRule,
        intended: Option<ChessMove>,
    ) -> ChessResult<DrawClaimEvaluation> {
        let evaluation = self.evaluate_draw_claim(claimer, rule, intended);
        match evaluation {
            DrawClaimEvaluation::Granted {
                rule,
                intended_move,
            } => {
                self.claimed_draw = Some(ClaimedDraw::new(
                    rule.reason(),
                    claimer,
                    intended_move,
                    self.ply(),
                ));
            }
            DrawClaimEvaluation::FailedIntendedMoveLegal { intended_move, .. } => {
                self.apply_move(intended_move)?;
            }
            DrawClaimEvaluation::FailedCurrentPosition { .. }
            | DrawClaimEvaluation::Inadmissible { .. } => {}
        }
        Ok(evaluation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChessBoard, ChessError};

    /// Internal consistency helper for the claimed-draw validation
    /// in `GameHistory::validate` is exercised through the public
    /// integration tests; here we only sanity-check that the
    /// terminal guard in `apply_move` observes latched claims.
    #[test]
    fn granted_claim_latches_and_blocks_further_moves() {
        let mut history =
            GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51")
                .unwrap();
        let evaluation = history
            .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None)
            .unwrap();
        assert!(evaluation.is_granted());
        assert_eq!(
            history.game_status(),
            ChessGameStatus::Draw {
                reason: DrawReason::FiftyMoveClaim
            }
        );
        let mv = ChessMove::parse_uci("g1f3").unwrap();
        assert_eq!(history.apply_move(mv), Err(ChessError::GameAlreadyOver));
        assert_eq!(history.validate(), Ok(()));
        assert_eq!(ChessBoard::new().halfmove_clock(), 0);
    }
}
