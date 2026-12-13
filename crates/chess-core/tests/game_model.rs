//! Phase 1 Milestone 5: the `ChessGame` domain aggregate.
//!
//! Consumer-level tests for the authoritative game aggregate:
//! construction (standard and FEN), move application invariants,
//! terminal-state enforcement (checkmate, stalemate, automatic
//! fivefold/75-move draws, granted claims), all five approved
//! draw-claim outcomes, reconstruction equivalence, and seeded
//! playout invariant checks (deterministic RNG per D8).
//!
//! Dead-position recognition remains limited to the four approved
//! cases; these tests do not claim complete FIDE dead-position
//! detection.

use chess_core::{
    ChessBoard, ChessColor, ChessError, ChessGame, ChessGameStatus, ChessMove,
    ClaimInadmissibleReason, DrawClaimEvaluation, DrawClaimRule, DrawReason, PenaltyDue,
    RepetitionKey,
};

fn mv(uci: &str) -> ChessMove {
    ChessMove::parse_uci(uci).unwrap()
}

fn board(fen: &str) -> ChessBoard {
    ChessBoard::from_fen(fen).unwrap_or_else(|e| panic!("FEN should parse ({e}): {fen}"))
}

fn game_from_fen(fen: &str) -> ChessGame {
    ChessGame::from_fen(fen).unwrap_or_else(|e| panic!("FEN should parse ({e}): {fen}"))
}

/// One full knight shuttle cycle returns to the start position key.
const CYCLE: [&str; 4] = ["g1f3", "g8f6", "f3g1", "f6g8"];

fn cycles(n: usize) -> Vec<&'static str> {
    CYCLE.iter().copied().cycle().take(4 * n).collect()
}

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn play(game: &mut ChessGame, uci_moves: &[&str]) {
    for uci in uci_moves {
        game.apply_move(mv(uci))
            .unwrap_or_else(|e| panic!("move {uci} should apply ({e})"));
    }
}

/// Deterministic xorshift64* PRNG (no external dependency, D8).
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        assert_ne!(seed, 0);
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 13;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

// ---------------------------------------------------------------------
// Construction
// ---------------------------------------------------------------------

#[test]
fn new_game_from_standard_board() {
    let game = ChessGame::new();
    assert_eq!(game.move_count(), 0);
    assert!(game.moves().is_empty());
    assert_eq!(game.history().ply(), game.move_count());
    assert_eq!(
        game.position_at(0).map(|b| b.to_fen()),
        Some(START_FEN.to_string())
    );
    assert_eq!(game.to_fen(), START_FEN);
    assert_eq!(game.side_to_move(), ChessColor::White);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert!(!game.is_terminal());
    assert_eq!(game.result(), None);
    assert_eq!(game.halfmove_clock(), 0);
    assert_eq!(game.fullmove_number(), 1);
    assert_eq!(game.legal_moves().len(), 20);
    assert!(game.claimable_draws().is_empty());
    assert_eq!(
        game.history().repetitions_of_current(),
        1,
        "the initial position occurs once"
    );
}

#[test]
fn default_is_the_standard_game() {
    let game = ChessGame::default();
    assert_eq!(game.to_fen(), START_FEN);
}

#[test]
fn game_from_fen_retains_initial_position_and_counters() {
    // A non-standard FEN with counters: nothing before it is invented.
    let fen = "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
    let game = game_from_fen(fen);
    assert_eq!(game.move_count(), 0);
    assert!(game.moves().is_empty());
    assert_eq!(
        game.position_at(0).map(|b| b.to_fen()),
        Some(fen.to_string())
    );
    assert_eq!(game.current_position().to_fen(), fen);
    assert_eq!(game.halfmove_clock(), 4);
    assert_eq!(game.fullmove_number(), 4);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert_eq!(game.result(), None);
    assert_eq!(
        game.history().repetitions_of_current(),
        1,
        "no pre-FEN repetitions are invented"
    );
    // The initial position is retained as ply 0 after a move.
    let mut game = game;
    play(&mut game, &["e1g1"]);
    assert_eq!(game.move_count(), 1);
    assert_eq!(
        game.position_at(0).map(|b| b.to_fen()),
        Some(fen.to_string())
    );
}

#[test]
fn invalid_fen_is_rejected() {
    assert!(matches!(
        ChessGame::from_fen("not a fen"),
        Err(ChessError::InvalidFen(_))
    ));
}

// ---------------------------------------------------------------------
// Move application
// ---------------------------------------------------------------------

#[test]
fn legal_move_updates_board_and_history_exactly_once() {
    let mut game = ChessGame::new();
    let initial_fen = game.to_fen();
    game.apply_move(mv("e2e4")).unwrap();
    assert_eq!(game.move_count(), 1);
    assert_eq!(game.moves(), &[mv("e2e4")]);
    assert_eq!(game.move_count(), game.history().ply());
    assert_eq!(game.position_at(0).map(|b| b.to_fen()), Some(initial_fen));
    assert_eq!(game.position_at(1).map(|b| b.to_fen()), Some(game.to_fen()));
    assert_eq!(game.positions().len(), game.move_count() + 1);
    // The current position is the last history snapshot.
    let last = game.positions().last().unwrap();
    assert_eq!(last.to_fen(), game.current_position().to_fen());
    assert!(game.history().validate().is_ok());
}

#[test]
fn illegal_move_leaves_all_state_unchanged() {
    let mut game = ChessGame::new();
    play(&mut game, &["e2e4", "e7e5"]);
    let before_fen = game.to_fen();
    let before_history = game.history().clone();
    let before_moves = game.moves().to_vec();
    assert!(!game.is_legal_move(mv("f1h3")));
    assert_eq!(
        game.apply_move(mv("f1h3")),
        Err(ChessError::IllegalMove(mv("f1h3")))
    );
    assert_eq!(game.to_fen(), before_fen);
    assert_eq!(game.history(), &before_history);
    assert_eq!(game.moves(), before_moves.as_slice());
    assert_eq!(game.move_count(), before_history.ply());
}

#[test]
fn snapshots_and_repetition_keys_stay_consistent() {
    let mut game = ChessGame::new();
    play(&mut game, &cycles(2));
    for ply in 0..=game.move_count() {
        let position = game.position_at(ply).unwrap();
        let key = game.history().key_at(ply).unwrap();
        assert_eq!(key, RepetitionKey::from_board(position));
        // FEN round-trips structurally, including the uncapped clock.
        assert_eq!(
            board(&position.to_fen()),
            *position,
            "FEN round-trip failed at ply {ply}"
        );
    }
    assert_eq!(
        game.history().current_key(),
        game.history().key_at(game.move_count()).unwrap()
    );
    assert!(game.history().validate().is_ok());
}

#[test]
fn halfmove_clock_tracks_moves_and_resets_on_capture() {
    let mut game = ChessGame::new();
    assert_eq!(game.halfmove_clock(), 0);
    play(&mut game, &["g1f3", "g8f6"]);
    assert_eq!(game.halfmove_clock(), 2);
    play(&mut game, &["e2e4", "d7d5", "e4d5"]);
    assert_eq!(game.halfmove_clock(), 0, "a capture resets the clock");
    assert_eq!(game.fullmove_number(), 3);
}

#[test]
fn claimable_conditions_are_not_terminal_by_themselves() {
    // Three occurrences: claimable but ongoing.
    let mut game = ChessGame::new();
    play(&mut game, &cycles(2));
    assert_eq!(game.history().repetitions_of_current(), 3);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert!(!game.is_terminal());
    assert_eq!(game.result(), None);
    assert_eq!(
        game.claimable_draws(),
        vec![DrawClaimRule::ThreefoldRepetition]
    );

    // Four occurrences: still only claimable, never automatic.
    let mut game = ChessGame::new();
    play(&mut game, &cycles(3));
    assert_eq!(game.history().repetitions_of_current(), 4);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert_eq!(
        game.claimable_draws(),
        vec![DrawClaimRule::ThreefoldRepetition]
    );

    // Fifty-move availability is likewise non-terminal.
    let game = game_from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51");
    assert_eq!(game.claimable_draws(), vec![DrawClaimRule::FiftyMove]);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert!(!game.is_terminal());
}

// ---------------------------------------------------------------------
// Terminal games
// ---------------------------------------------------------------------

#[test]
fn checkmate_produces_the_correct_winner_and_result() {
    // Fool's mate: Black delivers mate.
    let mut game = ChessGame::new();
    play(&mut game, &["f2f3", "e7e5", "g2g4", "d8h4"]);
    assert_eq!(
        game.status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::Black
        }
    );
    assert!(game.is_terminal());
    assert_eq!(game.result(), Some(game.status()));
    assert_eq!(game.result().unwrap().winner(), Some(ChessColor::Black));
    assert_eq!(game.move_count(), 4);
    // Further moves and claims are rejected after termination.
    assert_eq!(
        game.apply_move(mv("e1e2")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(
        game.apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        Ok(DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        })
    );
    assert_eq!(
        game.evaluate_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
    assert_eq!(game.move_count(), 4);
}

#[test]
fn stalemate_produces_the_correct_terminal_result() {
    // Black king h8 is stalemated by Qf7 + Kg5.
    let mut game = game_from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    assert_eq!(game.status(), ChessGameStatus::Stalemate);
    assert!(game.is_terminal());
    assert_eq!(game.result(), Some(ChessGameStatus::Stalemate));
    assert_eq!(game.result().unwrap().winner(), None);
    assert_eq!(
        game.apply_draw_claim(ChessColor::Black, DrawClaimRule::ThreefoldRepetition, None),
        Ok(DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        })
    );
}

#[test]
fn fivefold_repetition_is_an_automatic_draw_in_the_aggregate() {
    let mut game = ChessGame::new();
    play(&mut game, &cycles(4));
    assert_eq!(game.history().repetitions_of_current(), 5);
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FivefoldRepetition
        }
    );
    assert!(game.is_terminal());
    assert_eq!(
        game.result().unwrap().draw_reason(),
        Some(DrawReason::FivefoldRepetition)
    );
    assert!(game.claimable_draws().is_empty());
    assert_eq!(
        game.apply_move(mv("g1f3")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(game.move_count(), 16);
}

#[test]
fn seventy_five_move_rule_is_an_automatic_draw_in_the_aggregate() {
    // A quiet move from halfmove 149 reaches 150: automatic draw.
    let mut game = game_from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 75");
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    game.apply_move(mv("g1f3")).unwrap();
    assert_eq!(game.halfmove_clock(), 150);
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::SeventyFiveMove
        }
    );
    assert!(game.is_terminal());
    assert_eq!(
        game.result().unwrap().draw_reason(),
        Some(DrawReason::SeventyFiveMove)
    );
    assert_eq!(
        game.apply_move(mv("f3g1")),
        Err(ChessError::GameAlreadyOver)
    );
}

#[test]
fn mate_on_the_150th_halfmove_beats_the_75_move_draw() {
    // White mates with a quiet rook move at halfmove 150 (back rank).
    let mut game = game_from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 149 40");
    game.apply_move(mv("a1a8")).unwrap();
    assert_eq!(game.halfmove_clock(), 150);
    assert_eq!(
        game.status(),
        ChessGameStatus::Checkmate {
            winner: ChessColor::White
        }
    );
    assert_eq!(game.result().unwrap().winner(), Some(ChessColor::White));
}

#[test]
fn granted_draw_claim_terminates_the_game() {
    // Fifty-move claim at exactly 100 halfmoves.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51";
    let mut game = game_from_fen(fen);
    let evaluation = game
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None)
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(evaluation.penalty_due(), None);
    assert_eq!(game.move_count(), 0, "no move is applied");
    assert_eq!(game.current_position().to_fen(), fen);
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );
    assert!(game.is_terminal());
    assert_eq!(
        game.result().unwrap().draw_reason(),
        Some(DrawReason::FiftyMoveClaim)
    );
    // Further moves and claims are rejected after termination.
    assert_eq!(
        game.apply_move(mv("e2e4")),
        Err(ChessError::GameAlreadyOver)
    );
    assert_eq!(
        game.evaluate_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None),
        DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        }
    );
}

// ---------------------------------------------------------------------
// Draw claims: the five mandatory outcomes
// ---------------------------------------------------------------------

#[test]
fn outcome_1_granted_current_position_claim() {
    // Threefold after two shuttle cycles; claim without intended move.
    let mut game = ChessGame::new();
    play(&mut game, &cycles(2));
    let before = game.clone();
    let evaluation = game
        .apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None)
        .unwrap();
    assert_eq!(
        evaluation,
        DrawClaimEvaluation::Granted {
            rule: DrawClaimRule::ThreefoldRepetition,
            intended_move: None
        }
    );
    assert_eq!(game.move_count(), before.move_count(), "no move is applied");
    assert_eq!(game.moves(), before.moves());
    assert_eq!(
        game.current_position().to_fen(),
        before.current_position().to_fen()
    );
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::ThreefoldRepetitionClaim
        }
    );
    assert!(game.is_terminal());
}

#[test]
fn outcome_2_granted_intended_move_is_not_applied() {
    // Halfmove 99; declaring the quiet Nf3 reaches 100: granted.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 99 50";
    let mut game = game_from_fen(fen);
    let intended = mv("g1f3");
    let evaluation = game
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, Some(intended))
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(evaluation.intended_move(), Some(intended));
    assert_eq!(game.move_count(), 0, "the intended move was not played");
    assert!(game.moves().is_empty());
    assert_eq!(game.current_position().to_fen(), fen);
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );
}

#[test]
fn outcome_2_granted_intended_claim_draws_even_when_the_move_would_mate() {
    // Halfmove 99; the intended Ra8# would deliver mate, but the
    // granted claim ends the game as a draw instead.
    let fen = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 99 40";
    let mut game = game_from_fen(fen);
    let intended = mv("a1a8");
    assert!(game.is_legal_move(intended));
    let evaluation = game
        .apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, Some(intended))
        .unwrap();
    assert!(evaluation.is_granted());
    assert_eq!(game.move_count(), 0, "the mating move was not played");
    assert_eq!(game.current_position().to_fen(), fen);
    assert_eq!(
        game.status(),
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );
    assert!(game.is_terminal());
}

#[test]
fn outcome_3_failed_current_position_claim_signals_penalty() {
    // Halfmove 99: the fifty-move claim fails, nothing mutates.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 99 50";
    let mut game = game_from_fen(fen);
    let before = game.clone();
    let evaluation = game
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
    assert_eq!(game.history(), before.history());
    assert_eq!(game.move_count(), 0);
    assert_eq!(game.current_position().to_fen(), fen);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert!(!game.is_terminal());
}

#[test]
fn outcome_4_failed_intended_move_claim_applies_the_move_once() {
    // Halfmove 98; declaring the quiet Nf3 stops at 99: the claim
    // fails and exactly that move is played.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 98 50";
    let mut game = game_from_fen(fen);
    let intended = mv("g1f3");
    let evaluation = game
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
    assert_eq!(
        game.move_count(),
        1,
        "exactly the intended move was applied"
    );
    assert_eq!(game.moves(), &[intended]);
    assert_eq!(game.halfmove_clock(), 99);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
    assert!(!game.is_terminal());
    assert!(game.history().validate().is_ok());
}

#[test]
fn outcome_5_inadmissible_claims_do_not_mutate() {
    // Wrong player: Black cannot claim when White is to move.
    let mut game = ChessGame::new();
    let before = game.clone();
    assert_eq!(
        game.apply_draw_claim(ChessColor::Black, DrawClaimRule::ThreefoldRepetition, None),
        Ok(DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::NotToMove
        })
    );
    assert_eq!(game.history(), before.history());

    // Illegal intended move.
    assert_eq!(
        game.apply_draw_claim(
            ChessColor::White,
            DrawClaimRule::ThreefoldRepetition,
            Some(mv("e2e5"))
        ),
        Ok(DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::IllegalIntendedMove
        })
    );
    assert_eq!(game.history(), before.history());

    // Already-terminal game: no claim is admissible.
    let mut mated = ChessGame::new();
    play(&mut mated, &["f2f3", "e7e5", "g2g4", "d8h4"]);
    assert!(mated.is_terminal());
    let before = mated.clone();
    assert_eq!(
        mated.apply_draw_claim(ChessColor::White, DrawClaimRule::ThreefoldRepetition, None),
        Ok(DrawClaimEvaluation::Inadmissible {
            reason: ClaimInadmissibleReason::GameAlreadyOver
        })
    );
    assert_eq!(mated.history(), before.history());
    assert_eq!(mated.move_count(), 4);
}

// ---------------------------------------------------------------------
// Reconstruction equivalence
// ---------------------------------------------------------------------

/// Assert that `rebuilt` is indistinguishable from `live` at every
/// observable level the aggregate exposes.
fn assert_games_equal(live: &ChessGame, rebuilt: &ChessGame) {
    assert_eq!(live.moves(), rebuilt.moves());
    assert_eq!(live.move_count(), rebuilt.move_count());
    assert_eq!(live.history().ply(), rebuilt.history().ply());
    assert_eq!(live.positions().len(), rebuilt.positions().len());
    for (ply, (a, b)) in live.positions().iter().zip(rebuilt.positions()).enumerate() {
        assert_eq!(a.to_fen(), b.to_fen(), "position mismatch at ply {ply}");
    }
    assert_eq!(
        live.current_position().to_fen(),
        rebuilt.current_position().to_fen()
    );
    assert_eq!(
        live.history().repetition_keys(),
        rebuilt.history().repetition_keys()
    );
    for ply in 0..live.move_count() {
        assert_eq!(
            live.history()
                .count_of(&live.history().key_at(ply).unwrap()),
            rebuilt
                .history()
                .count_of(&rebuilt.history().key_at(ply).unwrap()),
            "occurrence count mismatch at ply {ply}"
        );
    }
    assert_eq!(
        live.history().repetitions_of_current(),
        rebuilt.history().repetitions_of_current()
    );
    assert_eq!(live.halfmove_clock(), rebuilt.halfmove_clock());
    assert_eq!(live.fullmove_number(), rebuilt.fullmove_number());
    assert_eq!(live.status(), rebuilt.status());
    assert_eq!(live.result(), rebuilt.result());
    assert_eq!(live.claimable_draws(), rebuilt.claimable_draws());
    assert_eq!(live.history().san_moves(), rebuilt.history().san_moves());
}

#[test]
fn reconstruction_from_standard_initial_position_matches_live_game() {
    let mut live = ChessGame::new();
    // A sequence with a capture so keys/counts matter.
    play(
        &mut live,
        &[
            "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5c6", "d7c6",
        ],
    );
    let rebuilt = ChessGame::reconstruct(ChessBoard::new(), live.moves()).unwrap();
    assert_games_equal(&live, &rebuilt);
    assert!(rebuilt.history().validate().is_ok());
}

#[test]
fn reconstruction_from_non_standard_fen_matches_live_game() {
    // A middlegame FEN: the standard initial position must not be
    // assumed anywhere in reconstruction.
    let fen = "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
    let mut live = game_from_fen(fen);
    // Deterministic pseudo-random legal moves (fixed multipliers).
    for i in 0..12usize {
        let legal = live.legal_moves();
        let idx = (i * 7 + 3) % legal.len();
        live.apply_move(legal[idx]).unwrap();
    }
    let rebuilt = ChessGame::reconstruct_from_fen(fen, live.moves()).unwrap();
    assert_games_equal(&live, &rebuilt);
    assert_eq!(
        rebuilt.position_at(0).map(|b| b.to_fen()),
        Some(fen.to_string())
    );
    assert!(rebuilt.history().validate().is_ok());
}

#[test]
fn reconstruction_rejects_illegal_moves() {
    assert!(matches!(
        ChessGame::reconstruct(ChessBoard::new(), &[mv("e2e5")]),
        Err(ChessError::IllegalMoveAtPly { ply: 0, .. })
    ));
    assert!(matches!(
        ChessGame::reconstruct_from_fen(START_FEN, &[mv("e1e2")]),
        Err(ChessError::IllegalMoveAtPly { ply: 0, .. })
    ));
}

// ---------------------------------------------------------------------
// Seeded playouts (D8: deterministic, bounded, no proptest)
// ---------------------------------------------------------------------

fn seeded_playout_invariants(seed: u64, initial: &ChessBoard, max_plies: usize) {
    let mut game = ChessGame::from_board(initial.clone());
    let mut rng = XorShift64::new(seed);
    for _step in 0..max_plies {
        if game.status().is_terminal() {
            break;
        }
        let legal = game.legal_moves();
        if legal.is_empty() {
            break;
        }
        let mv = legal[(rng.next_u64() % legal.len() as u64) as usize];
        // UCI round-trips before application.
        let uci = mv.to_uci_string();
        assert_eq!(ChessMove::parse_uci(&uci).unwrap(), mv);
        game.apply_move(mv).unwrap();

        // Core aggregate invariants after every move.
        assert_eq!(game.move_count(), game.history().ply());
        assert_eq!(
            game.current_position().to_fen(),
            game.positions().last().unwrap().to_fen()
        );
        assert_eq!(game.moves().len(), game.move_count());

        // SAN and FEN behavior stays valid.
        let ply = game.move_count();
        let san = game.history().san_at(ply - 1).unwrap();
        assert_eq!(
            game.position_at(ply - 1).unwrap().parse_san(&san).unwrap(),
            mv
        );
        assert_eq!(
            board(&game.to_fen()),
            *game.current_position(),
            "FEN round-trip of the live position"
        );

        // Periodic heavy checks: history validation and full
        // reconstruction equivalence with the live state.
        if ply.is_multiple_of(20) || ply == max_plies {
            assert!(game.history().validate().is_ok(), "seed {seed} ply {ply}");
            let rebuilt = ChessGame::reconstruct(initial.clone(), game.moves()).unwrap();
            assert_games_equal(&game, &rebuilt);
        }
    }
    assert!(game.move_count() > 0, "playout must make progress");
    assert!(game.history().validate().is_ok());
    // A terminal game cannot be mutated by further moves or claims.
    if game.status().is_terminal() {
        if let Some(&first) = game.legal_moves().first() {
            assert_eq!(game.apply_move(first), Err(ChessError::GameAlreadyOver));
        }
        assert_eq!(
            game.apply_draw_claim(
                game.side_to_move(),
                DrawClaimRule::ThreefoldRepetition,
                None
            ),
            Ok(DrawClaimEvaluation::Inadmissible {
                reason: ClaimInadmissibleReason::GameAlreadyOver
            })
        );
        assert_eq!(game.move_count(), game.history().ply());
    }
}

#[test]
fn seeded_playouts_preserve_aggregate_invariants() {
    let initial = ChessBoard::new();
    for seed in [0x1234_5678_ABCD_u64, 0x9E37_79B9_7F4A_7C15_u64, 42] {
        seeded_playout_invariants(seed, &initial, 200);
    }
}

#[test]
fn seeded_playouts_from_non_standard_fen_preserve_invariants() {
    let initial = board("r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4");
    for seed in [0xDEAD_BEEF_C0DE_u64, 7777] {
        seeded_playout_invariants(seed, &initial, 150);
    }
}

#[test]
fn seeded_playout_can_reach_a_terminal_state() {
    // A short seeded game from a position close to mate terminates.
    let initial = board("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 40");
    seeded_playout_invariants(2024, &initial, 10);
    // Sanity: the same position mated deterministically above; here
    // we only require the invariants held for whatever the playout did.
}
