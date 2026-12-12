//! Phase 1 Milestone 3: game termination and draw rules.
//!
//! Covers threefold/fifty-move claims (current-position and
//! intended-move modes), fivefold and seventy-five-move automatic
//! draws, the four approved dead-position cases (and near-miss
//! material that is deliberately *not* dead), checkmate precedence
//! over the 75-move rule, stalemate, terminal-state move rejection,
//! repeated claims, and FEN history boundaries — for both colors.

use chess_core::{
    ChessBoard, ChessColor, ChessError, ChessGameStatus, ChessMove, ClaimInadmissibleReason,
    DrawClaimEvaluation, DrawClaimRule, DrawReason, GameHistory, PenaltyDue, PositionStatus,
};

fn mv(uci: &str) -> ChessMove {
    ChessMove::parse_uci(uci).unwrap()
}

fn board(fen: &str) -> ChessBoard {
    ChessBoard::from_fen(fen).unwrap_or_else(|e| panic!("FEN should parse ({e}): {fen}"))
}

fn history_from_fen(fen: &str, uci_moves: &[&str]) -> GameHistory {
    let moves: Vec<ChessMove> = uci_moves.iter().map(|u| mv(u)).collect();
    GameHistory::reconstruct_from_fen(fen, &moves).unwrap()
}

fn start_history(uci_moves: &[&str]) -> GameHistory {
    let moves: Vec<ChessMove> = uci_moves.iter().map(|u| mv(u)).collect();
    GameHistory::reconstruct(ChessBoard::new(), &moves).unwrap()
}

/// One full knight shuttle cycle returns to the start position key.
const CYCLE: [&str; 4] = ["g1f3", "g8f6", "f3g1", "f6g8"];

fn cycles(n: usize) -> Vec<&'static str> {
    CYCLE.iter().copied().cycle().take(4 * n).collect()
}

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn assert_unchanged(history: &GameHistory, before: &GameHistory) {
    assert_eq!(history, before, "history must not have mutated");
}

// ---------------------------------------------------------------------
// Position-only status vs game-level status
// ---------------------------------------------------------------------

#[test]
fn position_status_is_not_game_status() {
    // Halfmove 150 is a game-history fact (seventy-five-move rule),
    // not a single-position fact: the board alone is simply ongoing,
    // while a history starting at that FEN is already drawn.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80";
    let board = board(fen);
    assert_eq!(board.position_status(), PositionStatus::Ongoing);
    assert!(!board.is_dead_position());

    let history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::SeventyFiveMove
        }
    );

    // Threefold repetition likewise exists only at game level: the
    // thrice-repeated board itself is an ordinary ongoing position.
    let repeated = start_history(&cycles(2));
    assert_eq!(repeated.repetitions_of_current(), 3);
    assert_eq!(
        repeated.current_position().position_status(),
        PositionStatus::Ongoing
    );
    assert_eq!(repeated.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(
        repeated.claimable_draws(),
        vec![DrawClaimRule::ThreefoldRepetition],
        "claimable availability is separate from status"
    );
}

// ---------------------------------------------------------------------
// Dead positions: the four approved cases, and near misses
// ---------------------------------------------------------------------

#[test]
fn approved_dead_positions_are_detected_for_both_colors() {
    let dead_same_color = [
        // K–K, both sides to move.
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 b - - 0 1",
        // K+B–K (White bishop f1; Black bishop g1).
        "4k3/8/8/8/8/8/8/4KB2 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K1b1 b - - 0 1",
        // K+N–K (White knight f1; Black knight g1).
        "4k3/8/8/8/8/8/8/4KN2 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K1n1 b - - 0 1",
        // K+B–K+B, bishops on the same square color:
        // Bc1 (even parity) and Bf8 (even parity).
        "4kb2/8/8/8/8/8/8/2BK4 w - - 0 1",
        "4kb2/8/8/8/8/8/8/2BK4 b - - 0 1",
    ];
    for fen in dead_same_color {
        let board = board(fen);
        assert!(board.is_dead_position(), "expected dead: {fen}");
        assert_eq!(
            board.position_status(),
            PositionStatus::DeadPosition,
            "{fen}"
        );
        let history = GameHistory::from_fen(fen).unwrap();
        assert_eq!(
            history.game_status(),
            ChessGameStatus::Draw {
                reason: DrawReason::DeadPosition
            },
            "{fen}"
        );
        assert!(history.claimable_draws().is_empty(), "{fen}");
        // No move can be applied to a dead-position history.
        assert_eq!(history.validate(), Ok(()), "{fen}");
    }
}

#[test]
fn non_dead_material_that_resembles_insufficient_material() {
    let not_dead = [
        // Opposite-color bishops K+B–K+B (Be8 odd parity vs Bc1 even):
        // mate is impossible in fact, but this is outside the four
        // approved cases, so it is deliberately not detected dead.
        "3kb3/8/8/8/8/8/8/2BK4 w - - 0 1",
        // K+N+N–K: mate is possible (helpmate exists), not dead.
        "4k3/8/8/8/8/8/8/4KNN1 w - - 0 1",
        // Two same-color bishops on one side: outside the approved
        // list (only K+B–K+B is recognized), not detected dead.
        "4k3/8/8/8/8/4B3/8/2BK4 w - - 0 1",
        // K+B–K+N: not an approved case.
        "4k2n/8/8/8/8/8/8/4KB2 w - - 0 1",
        // K+R–K: mate is possible.
        "4k3/8/8/8/8/8/8/4KR2 w - - 0 1",
        // Any pawn or queen rules deadness out.
        "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4KQ2 w - - 0 1",
    ];
    for fen in not_dead {
        let board = board(fen);
        assert!(!board.is_dead_position(), "expected not dead: {fen}");
        assert_eq!(board.position_status(), PositionStatus::Ongoing, "{fen}");
        let history = GameHistory::from_fen(fen).unwrap();
        assert_eq!(history.game_status(), ChessGameStatus::Ongoing, "{fen}");
    }
}

#[test]
fn dead_position_arising_after_a_move_ends_the_game() {
    // K+B vs K after White captures the last rook with the bishop:
    // Bc5xb6 leaves only K+B–K. (Black king safely on a8.)
    let fen = "k7/8/1r6/2B5/8/8/8/4K3 w - - 40 21";
    let mut history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    history.apply_move(mv("c5b6")).unwrap();
    assert!(!history.current_position().is_in_check(ChessColor::Black));
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::DeadPosition
        }
    );
    assert_eq!(
        history.apply_move(mv("a8b8")),
        Err(ChessError::GameAlreadyOver),
        "no moves after a dead-position draw"
    );
    assert_eq!(history.ply(), 1);
}

// ---------------------------------------------------------------------
// Checkmate / stalemate / check at game level
// ---------------------------------------------------------------------

#[test]
fn stalemate_is_terminal_at_game_level() {
    let fen = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
    let mut history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(history.game_status(), ChessGameStatus::Stalemate);
    assert!(history.game_status().is_terminal());
    assert_eq!(history.game_status().winner(), None);
    assert_eq!(
        history.apply_move(mv("h8g8")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(history.ply(), 0);
    // Claims on a finished game are inadmissible.
    assert_eq!(
        history.evaluate_draw_claim(ChessColor::Black, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
}

#[test]
fn check_is_ongoing_and_claims_remain_possible() {
    let fen = "4k3/4R3/8/8/8/8/8/4K3 b - - 0 1";
    let history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(history.game_status(), ChessGameStatus::Check);
    assert!(!history.game_status().is_terminal());
    assert!(history.claimable_draws().is_empty());
}

#[test]
fn checkmate_ends_game_for_both_winners() {
    // Fool's mate (Black wins).
    let mut history = start_history(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::Black
        }
    );
    assert_eq!(
        history.apply_move(mv("e1e2")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(history.ply(), 4);

    // Scholar's mate (White wins).
    let mut history = start_history(&["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"]);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::White
        }
    );
    assert_eq!(
        history.apply_move(mv("e8e7")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(history.ply(), 7);
}

// ---------------------------------------------------------------------
// Threefold repetition claims
// ---------------------------------------------------------------------

#[test]
fn threefold_current_claim_granted_at_third_occurrence() {
    let mut history = start_history(&cycles(2));
    assert_eq!(history.repetitions_of_current(), 3);
    let fen_before = history.current_position().to_fen();

    // Pure evaluation grants and does not mutate.
    let snapshot = history.clone();
    assert_eq!(
        history.evaluate_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Granted {
            rule: DrawClaimRule::ThreefoldRepetition,
            intended_move: None
        }
    );
    assert_unchanged(&history, &snapshot);

    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(evaluation.penalty_due(), None);
    // Board and history untouched by the claim itself.
    assert_eq!(history.current_position().to_fen(), fen_before);
    assert_eq!(history.ply(), 8);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::ThreefoldRepetitionClaim
        }
    );
    let claimed = history.claimed_draw().unwrap();
    assert_eq!(claimed.reason(), DrawReason::ThreefoldRepetitionClaim);
    assert_eq!(claimed.claimer(), ChessColor::White);
    assert_eq!(claimed.intended_move(), None);
    assert_eq!(claimed.ply(), 8);
    assert_eq!(history.validate(), Ok(()));
    // No moves after a claimed draw.
    assert_eq!(
        history.apply_move(mv("g1f3")),
        Err(ChessError::GameAlreadyOver)
    );
}

#[test]
fn threefold_current_claim_unavailable_below_third_occurrence() {
    // One cycle: start key has occurred twice.
    let mut history = start_history(&cycles(1));
    assert_eq!(history.repetitions_of_current(), 2);
    assert!(history.claimable_draws().is_empty());
    let snapshot = history.clone();

    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::FailedCurrentPosition {
            rule: DrawClaimRule::ThreefoldRepetition,
            penalty_due: PenaltyDue {
                beneficiary: ChessColor::Black
            }
        }
    );
    assert!(evaluation.penalty_due().is_some());
    assert_unchanged(&history, &snapshot);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(history.claimed_draw(), None);

    // The game simply continues: shuttle once more and the same
    // claim now succeeds.
    for uci in CYCLE {
        history.apply_move(mv(uci)).unwrap();
    }
    assert_eq!(history.repetitions_of_current(), 3);
    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert!(evaluation.is_granted());
}

#[test]
fn threefold_intended_move_claim_grants_without_playing_the_move() {
    // Two cycles minus the last move: Black to move at ply 7 will
    // repeat the start position for the third time with ...Ng8.
    let mut history = start_history(&cycles(2)[..7]);
    assert_eq!(history.ply(), 7);
    assert_eq!(history.current_position().side_to_move(), ChessColor::Black);
    let fen_before = history.current_position().to_fen();
    let intended = mv("f6g8");

    // Pure evaluation already grants (target count 3) and mutates
    // nothing.
    let snapshot = history.clone();
    assert_eq!(
        history.evaluate_draw_claim(
            ChessColor::Black,
            DrawClaimRule::ThreefoldRepetition,
            Some(intended)
        ),
        DrawClaimEvaluation::Granted {
            rule: DrawClaimRule::ThreefoldRepetition,
            intended_move: Some(intended)
        }
    );
    assert_unchanged(&history, &snapshot);

    let evaluation = history
        .apply_draw_claim(
            ChessColor::Black,
            DrawClaimRule::ThreefoldRepetition,
            Some(intended),
        )
        .unwrap();
    assert!(evaluation.is_granted());
    // The intended move was NOT played: ply, move list, and board
    // are exactly as before the claim. The knight is still on f6.
    assert_eq!(history.ply(), 7);
    assert_eq!(history.current_position().to_fen(), fen_before);
    assert_eq!(
        history
            .current_position()
            .piece_at(chess_core::ChessSquare::parse("f6").unwrap()),
        Some((ChessColor::Black, chess_core::ChessPiece::Knight))
    );
    assert_eq!(history.moves().len(), 7);
    assert_eq!(history.moves()[6], mv("f3g1"), "last played move is ply 7");
    assert_eq!(
        history.moves(),
        cycles(2)[..7]
            .iter()
            .map(|u| mv(u))
            .collect::<Vec<_>>()
            .as_slice(),
        "move list is exactly the seven moves played before the claim"
    );
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::ThreefoldRepetitionClaim
        }
    );
    // Metadata records the intended move and the claimer/ply.
    let claimed = history.claimed_draw().unwrap();
    assert_eq!(claimed.claimer(), ChessColor::Black);
    assert_eq!(claimed.intended_move(), Some(intended));
    assert_eq!(claimed.ply(), 7);
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn failed_intended_move_claim_plays_the_move_and_signals_penalty() {
    // White declares Nf3 claiming threefold; the target position is
    // a first occurrence, so the claim fails and the move is played.
    let mut history = GameHistory::new(ChessBoard::new());
    let intended = mv("g1f3");
    let snapshot = history.clone();

    // Pure evaluation predicts failure + played-move status, and
    // mutates nothing.
    assert_eq!(
        history.evaluate_draw_claim(
            ChessColor::White,
            DrawClaimRule::ThreefoldRepetition,
            Some(intended)
        ),
        DrawClaimEvaluation::FailedIntendedMoveLegal {
            rule: DrawClaimRule::ThreefoldRepetition,
            intended_move: intended,
            penalty_due: PenaltyDue {
                beneficiary: ChessColor::Black
            },
            status_after_intended_move: ChessGameStatus::Ongoing
        }
    );
    assert_unchanged(&history, &snapshot);

    let evaluation = history
        .apply_draw_claim(
            ChessColor::White,
            DrawClaimRule::ThreefoldRepetition,
            Some(intended),
        )
        .unwrap();
    assert!(!evaluation.is_granted());
    assert_eq!(
        evaluation.penalty_due(),
        Some(PenaltyDue {
            beneficiary: ChessColor::Black
        })
    );
    // Exactly one normal move was applied.
    assert_eq!(history.ply(), 1);
    assert_eq!(history.moves(), &[intended]);
    assert_eq!(
        history.current_position().to_fen(),
        "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1"
    );
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(history.claimed_draw(), None);
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn granted_intended_claim_draws_even_when_the_move_would_mate() {
    // Fool's-mate position with halfmove 99, Black to move. The
    // intended ...Qh4 is checkmate, but it is a quiet move reaching
    // halfmove 100, so a fifty-move intended claim is granted and
    // the mating move is never played.
    let fen = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 99 2";
    let mut history = GameHistory::from_fen(fen).unwrap();
    let intended = mv("d8h4");
    assert!(history.current_position().is_legal_move(intended));

    let evaluation = history
        .apply_draw_claim(ChessColor::Black, DrawClaimRule::FiftyMove, Some(intended))
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::Granted {
            rule: DrawClaimRule::FiftyMove,
            intended_move: Some(intended)
        }
    );
    // Not checkmate: the move was never played.
    assert_eq!(history.ply(), 0);
    assert!(history.moves().is_empty());
    assert_eq!(history.current_position().to_fen(), fen);
    assert_eq!(
        history.current_position().position_status(),
        PositionStatus::Ongoing
    );
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );
    assert_eq!(
        history.claimed_draw().unwrap().intended_move(),
        Some(intended)
    );
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn failed_intended_mating_move_is_played_and_mate_wins() {
    // Same position, but Black claims threefold with ...Qh4: the
    // target is a first occurrence, so the claim fails, the move is
    // played, and checkmate (not a draw) results.
    let fen = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 99 2";
    let mut history = GameHistory::from_fen(fen).unwrap();
    let intended = mv("d8h4");

    let evaluation = history
        .apply_draw_claim(
            ChessColor::Black,
            DrawClaimRule::ThreefoldRepetition,
            Some(intended),
        )
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::FailedIntendedMoveLegal {
            rule: DrawClaimRule::ThreefoldRepetition,
            intended_move: intended,
            penalty_due: PenaltyDue {
                beneficiary: ChessColor::White
            },
            status_after_intended_move: ChessGameStatus::Checkmate {
                winner: ChessColor::Black
            }
        }
    );
    assert_eq!(history.ply(), 1);
    assert_eq!(history.moves(), &[intended]);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::Black
        }
    );
    assert_eq!(history.claimed_draw(), None);
}

// ---------------------------------------------------------------------
// Fivefold repetition (automatic)
// ---------------------------------------------------------------------

#[test]
fn fivefold_repetition_is_an_automatic_draw() {
    let mut history = start_history(&cycles(4));
    assert_eq!(history.ply(), 16);
    assert_eq!(history.repetitions_of_current(), 5);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FivefoldRepetition
        }
    );
    assert!(history.claimable_draws().is_empty());
    // No claim is required or possible afterwards.
    assert_eq!(
        history.evaluate_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
    assert_eq!(
        history.apply_move(mv("g1f3")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(history.ply(), 16);
    assert_eq!(history.claimed_draw(), None);
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn fourfold_is_still_only_claimable_not_automatic() {
    let history = start_history(&cycles(3));
    assert_eq!(history.repetitions_of_current(), 4);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(
        history.claimable_draws(),
        vec![DrawClaimRule::ThreefoldRepetition]
    );
}

// ---------------------------------------------------------------------
// Fifty-move claims and the seventy-five-move automatic draw
// ---------------------------------------------------------------------

#[test]
fn fifty_move_claim_at_exactly_100_halfmoves_both_colors() {
    // White to move at halfmove 100.
    let fen_white = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51";
    let mut history = GameHistory::from_fen(fen_white).unwrap();
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(history.claimable_draws(), vec![DrawClaimRule::FiftyMove]);
    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None)
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(history.ply(), 0);
    assert_eq!(history.current_position().to_fen(), fen_white);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );

    // Black to move at halfmove 100, claimed by Black.
    let fen_black = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 100 51";
    let mut history = GameHistory::from_fen(fen_black).unwrap();
    assert_eq!(history.claimable_draws(), vec![DrawClaimRule::FiftyMove]);
    let evaluation = history
        .apply_draw_claim(ChessColor::Black, DrawClaimRule::FiftyMove, None)
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(history.claimed_draw().unwrap().claimer(), ChessColor::Black);
}

#[test]
fn fifty_move_claim_unavailable_at_99_halfmoves() {
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 99 50";
    let mut history = GameHistory::from_fen(fen).unwrap();
    assert!(history.claimable_draws().is_empty());
    let snapshot = history.clone();
    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None)
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::FailedCurrentPosition {
            rule: DrawClaimRule::FiftyMove,
            penalty_due: PenaltyDue {
                beneficiary: ChessColor::Black
            }
        }
    );
    assert_unchanged(&history, &snapshot);
}

#[test]
fn fifty_move_intended_claim_crossing_to_100_grants_without_playing() {
    // Halfmove 99, White declares Nf3 (quiet): the target reaches
    // 100 halfmoves, so the claim is granted and Nf3 is not played.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 99 50";
    let mut history = GameHistory::from_fen(fen).unwrap();
    let intended = mv("g1f3");
    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, Some(intended))
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(evaluation.intended_move(), Some(intended));
    assert_eq!(history.ply(), 0);
    assert_eq!(history.current_position().to_fen(), fen);
    assert_eq!(
        history.claimed_draw().unwrap().intended_move(),
        Some(intended)
    );
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn fifty_move_intended_claim_stopping_at_99_fails_and_plays() {
    // Halfmove 98 + quiet intended move = 99: claim fails, move is
    // played, penalty signaled to Black.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 98 50";
    let mut history = GameHistory::from_fen(fen).unwrap();
    let intended = mv("g1f3");
    let evaluation = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, Some(intended))
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::FailedIntendedMoveLegal {
            rule: DrawClaimRule::FiftyMove,
            intended_move: intended,
            penalty_due: PenaltyDue {
                beneficiary: ChessColor::Black
            },
            status_after_intended_move: ChessGameStatus::Ongoing
        }
    );
    assert_eq!(history.ply(), 1);
    assert_eq!(history.current_position().halfmove_clock(), 99);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
}

#[test]
fn fifty_and_threefold_claimable_together() {
    // Startpos FEN at halfmove 92 plus two quiet shuttle cycles:
    // halfmove reaches exactly 100 with the third occurrence.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 92 47";
    let history = history_from_fen(fen, &cycles(2));
    assert_eq!(history.current_position().halfmove_clock(), 100);
    assert_eq!(history.repetitions_of_current(), 3);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    assert_eq!(
        history.claimable_draws(),
        vec![DrawClaimRule::ThreefoldRepetition, DrawClaimRule::FiftyMove]
    );
}

#[test]
fn seventy_five_move_rule_is_automatic_at_150() {
    // Reaching 150 by a quiet move ends the game with no claim.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75";
    let mut history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
    history.apply_move(mv("g1f3")).unwrap();
    assert_eq!(history.current_position().halfmove_clock(), 150);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::SeventyFiveMove
        }
    );
    assert_eq!(history.claimed_draw(), None);
    assert_eq!(
        history.apply_move(mv("g8f6")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(history.ply(), 1);

    // A history whose FEN already sits at 150 starts drawn.
    let at_150 =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 150 76")
            .unwrap();
    assert_eq!(
        at_150.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::SeventyFiveMove
        }
    );
    assert!(at_150.claimable_draws().is_empty());
}

#[test]
fn checkmate_on_the_150th_halfmove_beats_the_75_move_draw() {
    // Black mates with a quiet move at halfmove 150 (...Qh4#).
    let fen_black = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 149 2";
    let mut history = GameHistory::from_fen(fen_black).unwrap();
    history.apply_move(mv("d8h4")).unwrap();
    assert_eq!(history.current_position().halfmove_clock(), 150);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::Black
        }
    );

    // White mates with a quiet rook move at halfmove 150 (back rank).
    let fen_white = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 149 40";
    let mut history = GameHistory::from_fen(fen_white).unwrap();
    history.apply_move(mv("a1a8")).unwrap();
    assert_eq!(history.current_position().halfmove_clock(), 150);
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::White
        }
    );
}

#[test]
fn pawn_move_or_capture_resets_the_75_move_clock() {
    // At 149, a pawn move resets to 0 instead of drawing.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75";
    let mut history = GameHistory::from_fen(fen).unwrap();
    history.apply_move(mv("e2e4")).unwrap();
    assert_eq!(history.current_position().halfmove_clock(), 0);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);

    // At 149, a capture resets to 0.
    let fen = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 149 76";
    let mut history = GameHistory::from_fen(fen).unwrap();
    history.apply_move(mv("e4d5")).unwrap();
    assert_eq!(history.current_position().halfmove_clock(), 0);
    assert_eq!(history.game_status(), ChessGameStatus::Ongoing);
}

// ---------------------------------------------------------------------
// Inadmissible claims: wrong player, illegal intended move
// ---------------------------------------------------------------------

#[test]
fn wrong_player_claim_is_inadmissible_without_mutation() {
    let mut history = GameHistory::new(ChessBoard::new());
    let snapshot = history.clone();

    // Current-position claim by the player not to move.
    assert_eq!(
        history.evaluate_draw_claim(ChessColor::Black, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::NotToMove
        }
    );
    // Intended-move claim by the player not to move (her move is
    // otherwise legal): still NotToMove, checked before legality.
    assert_eq!(
        history.evaluate_draw_claim(
            ChessColor::Black,
            DrawClaimRule::FiftyMove,
            Some(mv("g8f6"))
        ),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::NotToMove
        }
    );
    let evaluation = history
        .apply_draw_claim(
            ChessColor::Black,
            DrawClaimRule::FiftyMove,
            Some(mv("g8f6")),
        )
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::NotToMove
        }
    );
    assert_eq!(evaluation.penalty_due(), None);
    assert_unchanged(&history, &snapshot);

    // Wrong player at a genuinely fifty-move position: White to
    // move at halfmove 100, Black claims. Still NotToMove.
    let mut at_100 =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51")
            .unwrap();
    let snapshot100 = at_100.clone();
    assert_eq!(
        at_100
            .apply_draw_claim(ChessColor::Black, DrawClaimRule::FiftyMove, None)
            .unwrap(),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::NotToMove
        }
    );
    assert_unchanged(&at_100, &snapshot100);
}

#[test]
fn illegal_intended_move_is_inadmissible_without_mutation() {
    let mut history = GameHistory::new(ChessBoard::new());
    let snapshot = history.clone();
    for uci in ["e2e5", "f3f3", "g8f6"] {
        // g8f6 is Black's piece while White is to move: illegal for
        // the claimant White, hence IllegalIntendedMove.
        let evaluation = history
            .apply_draw_claim(
                ChessColor::White,
                DrawClaimRule::ThreefoldRepetition,
                Some(mv(uci)),
            )
            .unwrap();
        assert_eq!(
            evaluation,
            DrawClaimEvaluation::Inadmissible {
                reason: ClaimInadmissibleReason::IllegalIntendedMove
            },
            "{uci}"
        );
        assert_unchanged(&history, &snapshot);
    }
    assert_eq!(history.current_position().to_fen(), START_FEN);
    assert_eq!(history.validate(), Ok(()));
}

// ---------------------------------------------------------------------
// FEN history boundaries for claims
// ---------------------------------------------------------------------

#[test]
fn fen_boundary_repetitions_before_the_fen_are_not_counted() {
    // A real game reaches the start position for the third time...
    let live = start_history(&cycles(2));
    assert_eq!(live.repetitions_of_current(), 3);
    // ...but a history *started* from that position's FEN knows it
    // only once, so no threefold claim exists yet.
    let fen = live.current_position().to_fen();
    let mut restarted = GameHistory::from_fen(&fen).unwrap();
    assert_eq!(restarted.repetitions_of_current(), 1);
    assert!(restarted.claimable_draws().is_empty());
    let evaluation = restarted
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert!(matches!(
        evaluation,
        DrawClaimEvaluation::FailedCurrentPosition { .. }
    ));

    // One shuttle cycle inside the restarted history makes the
    // second known occurrence — still not claimable.
    for uci in CYCLE {
        restarted.apply_move(mv(uci)).unwrap();
    }
    assert_eq!(restarted.repetitions_of_current(), 2);
    assert!(restarted.claimable_draws().is_empty());
}

#[test]
fn fen_supplies_the_halfmove_clock_for_fifty_move_claims() {
    // Unlike repetitions, the halfmove clock is part of the supplied
    // FEN state: a FEN at halfmove 100 is immediately claimable.
    let history =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51")
            .unwrap();
    assert_eq!(history.claimable_draws(), vec![DrawClaimRule::FiftyMove]);
    // And 149 + one quiet move crosses into the automatic draw even
    // in a fresh FEN history.
    let mut history =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75")
            .unwrap();
    history.apply_move(mv("g1f3")).unwrap();
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::SeventyFiveMove
        }
    );
}

// ---------------------------------------------------------------------
// Repeated claims and operations after terminal results
// ---------------------------------------------------------------------

#[test]
fn repeated_claim_after_granted_claim_is_inadmissible_and_idempotent() {
    let mut history = start_history(&cycles(2));
    let first = history
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert!(first.is_granted());
    let snapshot = history.clone();

    // Evaluating again: game already over.
    assert_eq!(
        history.evaluate_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
    // Applying again (also with an intended move, either rule):
    // inadmissible, no mutation, latched claim unchanged.
    for (rule, intended) in [
        (DrawClaimRule::ThreefoldRepetition, None),
        (DrawClaimRule::FiftyMove, Some(mv("g1f3"))),
    ] {
        assert_eq!(
            history
                .apply_draw_claim(ChessColor::White, rule, intended)
                .unwrap(),
            DrawClaimEvaluation::Inadmissible {
                reason: ClaimInadmissibleReason::GameAlreadyOver
            }
        );
        assert_unchanged(&history, &snapshot);
    }
    assert_eq!(
        history.game_status(),
        ChessGameStatus::Draw {
            reason: DrawReason::ThreefoldRepetitionClaim
        }
    );
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn claims_and_moves_after_automatic_draws_do_not_mutate() {
    // Fivefold history: claims and moves rejected.
    let mut fivefold = start_history(&cycles(4));
    let snapshot = fivefold.clone();
    assert_eq!(
        fivefold
            .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
            .unwrap(),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
    assert_eq!(
        fivefold.apply_move(mv("g1f3")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_unchanged(&fivefold, &snapshot);

    // Seventy-five-move history (FEN-sitting at 150): same.
    let mut at_150 =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80")
            .unwrap();
    let snapshot150 = at_150.clone();
    assert_eq!(
        at_150
            .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None)
            .unwrap(),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
    assert_eq!(
        at_150.apply_move(mv("g1f3")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_unchanged(&at_150, &snapshot150);
}

#[test]
fn evaluation_helpers_report_penalty_and_intended_move() {
    let granted = DrawClaimEvaluation::Granted {
        rule: DrawClaimRule::FiftyMove,
        intended_move: Some(mv("g1f3")),
    };
    assert!(granted.is_granted());
    assert_eq!(granted.penalty_due(), None);
    assert_eq!(granted.intended_move(), Some(mv("g1f3")));

    let failed_current = DrawClaimEvaluation::FailedCurrentPosition {
        rule: DrawClaimRule::FiftyMove,
        penalty_due: PenaltyDue {
            beneficiary: ChessColor::Black,
        },
    };
    assert!(!failed_current.is_granted());
    assert_eq!(failed_current.intended_move(), None);
    assert_eq!(
        failed_current.penalty_due(),
        Some(PenaltyDue {
            beneficiary: ChessColor::Black
        })
    );

    let inadmissible = DrawClaimEvaluation::Inadmissible {
        reason: ClaimInadmissibleReason::NotToMove,
    };
    assert!(!inadmissible.is_granted());
    assert_eq!(inadmissible.penalty_due(), None);
    assert_eq!(inadmissible.intended_move(), None);
}
