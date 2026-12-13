//! M1 pre-approval verification (Phase 1): halfmove-clock/FEN boundary
//! values, all four standard castling moves, and public-API
//! `is_in_check` — exercised only through the public `chess_core` API.
//!
//! The engine-differential half of the `is_in_check` coverage lives in
//! the crate's unit tests (`board::tests`), which can compare against
//! the internal engine's `checkers()`; this file proves the same
//! behaviors are reachable and correct for external callers.

use chess_core::{ChessBoard, ChessCastleRights, ChessColor, ChessMove, ChessPiece, ChessSquare};

fn sq(name: &str) -> ChessSquare {
    ChessSquare::parse(name).unwrap()
}

fn mv(uci: &str) -> ChessMove {
    ChessMove::parse_uci(uci).unwrap()
}

fn apply(board: &ChessBoard, uci: &str) -> ChessBoard {
    board.apply(mv(uci)).unwrap()
}

// ---------------------------------------------------------------------
// Halfmove clock boundaries: 99, 100, 149, 150, 151 (amendment A)
// ---------------------------------------------------------------------

const STARTPOS: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - {hm} 77";

#[test]
fn halfmove_boundaries_round_trip_and_clone() {
    for hm in [99u32, 100, 149, 150, 151] {
        let fen = STARTPOS.replace("{hm}", &hm.to_string());
        let board = ChessBoard::from_fen(&fen).unwrap();
        assert_eq!(board.halfmove_clock(), hm, "halfmove_clock for {fen}");
        assert_eq!(board.fullmove_number(), 77, "fullmove for {fen}");
        assert_eq!(board.to_fen(), fen, "FEN round-trip for {fen}");
        // Re-parsing the exported FEN is structurally identical.
        let reparsed = ChessBoard::from_fen(&board.to_fen()).unwrap();
        assert_eq!(reparsed, board, "reparse equality for {fen}");

        // Cloning preserves the uncapped counter and fullmove number,
        // including above the engine's internal cap of 100.
        let cloned = board.clone();
        assert_eq!(cloned, board);
        assert_eq!(cloned.halfmove_clock(), hm);
        assert_eq!(cloned.to_fen(), fen);

        // Quiet moves increment (also beyond 150); fullmove number is
        // preserved after White's move and increments after Black's.
        let after_white = apply(&board, "g1f3");
        assert_eq!(after_white.halfmove_clock(), hm + 1, "quiet W, hm={hm}");
        assert_eq!(after_white.fullmove_number(), 77);
        assert!(after_white.to_fen().ends_with(&format!(" {} 77", hm + 1)));
        assert_eq!(after_white.clone().halfmove_clock(), hm + 1);

        let after_black = apply(&after_white, "g8f6");
        assert_eq!(after_black.halfmove_clock(), hm + 2, "quiet B, hm={hm}");
        assert_eq!(
            after_black.fullmove_number(),
            78,
            "fullmove after B, hm={hm}"
        );
        assert!(after_black.to_fen().ends_with(&format!(" {} 78", hm + 2)));

        // The original board is unchanged by `apply` (immutable style).
        assert_eq!(board.halfmove_clock(), hm);
        assert_eq!(board.to_fen(), fen);
    }
}

#[test]
fn halfmove_resets_on_pawn_move_capture_and_en_passant_at_boundaries() {
    for hm in [99u32, 100, 149, 150, 151] {
        // Pawn move resets.
        let fen = STARTPOS.replace("{hm}", &hm.to_string());
        let board = ChessBoard::from_fen(&fen).unwrap();
        let after = apply(&board, "e2e4");
        assert_eq!(after.halfmove_clock(), 0, "pawn reset, hm={hm}");
        assert_eq!(after.fullmove_number(), 77);
        assert!(after.to_fen().ends_with(" 0 77"));

        // Ordinary capture resets: white pawn e4 captures pawn d5.
        let fen = format!("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - {hm} 2");
        let board = ChessBoard::from_fen(&fen).unwrap();
        assert_eq!(board.halfmove_clock(), hm, "capture setup, hm={hm}");
        let after = apply(&board, "e4d5");
        assert_eq!(after.halfmove_clock(), 0, "capture reset, hm={hm}");
        assert_eq!(
            after.piece_at(sq("d5")),
            Some((ChessColor::White, ChessPiece::Pawn))
        );
        assert_eq!(after.piece_at(sq("e4")), None);

        // En-passant capture resets: white pawn e5 captures e.p. on d6,
        // removing the black pawn on d5.
        let fen = format!("rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 {hm} 2");
        let board = ChessBoard::from_fen(&fen).unwrap();
        assert_eq!(board.halfmove_clock(), hm, "ep setup, hm={hm}");
        assert_eq!(board.en_passant(), Some(sq("d6")));
        let after = apply(&board, "e5d6");
        assert_eq!(after.halfmove_clock(), 0, "en-passant reset, hm={hm}");
        assert_eq!(
            after.piece_at(sq("d6")),
            Some((ChessColor::White, ChessPiece::Pawn))
        );
        assert_eq!(after.piece_at(sq("d5")), None, "ep captured pawn removed");
        assert_eq!(after.en_passant(), None);
    }
}

#[test]
fn halfmove_100_is_not_a_cap_in_the_public_api() {
    // 100 is the internal engine's cap only; the public counter passes
    // through it and beyond without clamping or wrapping.
    let fen = STARTPOS.replace("{hm}", "100");
    let board = ChessBoard::from_fen(&fen).unwrap();
    let board = apply(&board, "g1f3");
    assert_eq!(board.halfmove_clock(), 101);
    assert!(board.to_fen().ends_with(" 101 77"));
    let board = apply(&board, "g8f6");
    assert_eq!(board.halfmove_clock(), 102);
    assert!(board.to_fen().ends_with(" 102 78"));
}

// ---------------------------------------------------------------------
// All four standard castling moves through the public API
// ---------------------------------------------------------------------

struct CastleCase {
    fen: &'static str,
    uci: &'static str,
    mover: ChessColor,
    king_to: &'static str,
    rook_from: &'static str,
    rook_to: &'static str,
    empty_after: &'static [&'static str],
    mover_piece: ChessColor,
    expected_rights: ChessCastleRights,
    expected_fen_suffix: &'static str,
}

#[test]
fn all_four_castling_moves_end_to_end() {
    let white_start = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    let black_start = "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1";
    let cases = [
        CastleCase {
            fen: white_start,
            uci: "e1g1",
            mover: ChessColor::White,
            king_to: "g1",
            rook_from: "h1",
            rook_to: "f1",
            empty_after: &["e1", "h1"],
            mover_piece: ChessColor::White,
            expected_rights: ChessCastleRights {
                white_kingside: false,
                white_queenside: false,
                black_kingside: true,
                black_queenside: true,
            },
            expected_fen_suffix: " b kq - 1 1",
        },
        CastleCase {
            fen: white_start,
            uci: "e1c1",
            mover: ChessColor::White,
            king_to: "c1",
            rook_from: "a1",
            rook_to: "d1",
            empty_after: &["e1", "a1"],
            mover_piece: ChessColor::White,
            expected_rights: ChessCastleRights {
                white_kingside: false,
                white_queenside: false,
                black_kingside: true,
                black_queenside: true,
            },
            expected_fen_suffix: " b kq - 1 1",
        },
        CastleCase {
            fen: black_start,
            uci: "e8g8",
            mover: ChessColor::Black,
            king_to: "g8",
            rook_from: "h8",
            rook_to: "f8",
            empty_after: &["e8", "h8"],
            mover_piece: ChessColor::Black,
            expected_rights: ChessCastleRights {
                white_kingside: true,
                white_queenside: true,
                black_kingside: false,
                black_queenside: false,
            },
            expected_fen_suffix: " w KQ - 1 2",
        },
        CastleCase {
            fen: black_start,
            uci: "e8c8",
            mover: ChessColor::Black,
            king_to: "c8",
            rook_from: "a8",
            rook_to: "d8",
            empty_after: &["e8", "a8"],
            mover_piece: ChessColor::Black,
            expected_rights: ChessCastleRights {
                white_kingside: true,
                white_queenside: true,
                black_kingside: false,
                black_queenside: false,
            },
            expected_fen_suffix: " w KQ - 1 2",
        },
    ];

    let expected_fens = [
        "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1",
        "r3k2r/8/8/8/8/8/8/2KR3R b kq - 1 1",
        "r4rk1/8/8/8/8/8/8/R3K2R w KQ - 1 2",
        "2kr3r/8/8/8/8/8/8/R3K2R w KQ - 1 2",
    ];

    for (case, expected_fen) in cases.iter().zip(expected_fens.iter()) {
        let board = ChessBoard::from_fen(case.fen).unwrap();
        assert_eq!(board.side_to_move(), case.mover);

        // Parsing: UCI parses and formats back identically (the public
        // form is the king's destination, not the engine's
        // king-captures-rook encoding).
        let castle = ChessMove::parse_uci(case.uci).unwrap();
        assert_eq!(castle.to_uci_string(), case.uci);
        assert_eq!(castle.promotion, None);

        // Generation: the move is offered among legal moves in public
        // UCI form, and `is_legal_move` agrees.
        assert!(
            board.legal_moves().contains(&castle),
            "{} must be generated in {}",
            case.uci,
            case.fen
        );
        assert!(board.is_legal_move(castle));

        // Preconditions: king and rook on their home squares.
        let king_from = if case.mover == ChessColor::White {
            "e1"
        } else {
            "e8"
        };
        assert_eq!(
            board.piece_at(sq(king_from)),
            Some((case.mover_piece, ChessPiece::King))
        );
        assert_eq!(
            board.piece_at(sq(case.rook_from)),
            Some((case.mover_piece, ChessPiece::Rook))
        );

        // Application: king and rook land correctly; vacated squares
        // are empty; mover's castling rights are gone, opponent's kept.
        let after = board.apply(castle).unwrap();
        assert_eq!(
            after.piece_at(sq(case.king_to)),
            Some((case.mover_piece, ChessPiece::King)),
            "king after {}",
            case.uci
        );
        assert_eq!(
            after.piece_at(sq(case.rook_to)),
            Some((case.mover_piece, ChessPiece::Rook)),
            "rook after {}",
            case.uci
        );
        for empty in case.empty_after {
            assert_eq!(
                after.piece_at(sq(empty)),
                None,
                "{empty} after {}",
                case.uci
            );
        }
        assert_eq!(after.piece_at(sq(case.rook_from)), None);
        assert_eq!(
            after.castling_rights(),
            case.expected_rights,
            "rights after {}",
            case.uci
        );
        assert_eq!(
            after.castling_rights_for(case.mover),
            ChessCastleRights::default(),
            "mover rights after {}",
            case.uci
        );
        assert_eq!(after.side_to_move(), case.mover.opposite());
        assert_eq!(after.halfmove_clock(), 1, "castling increments halfmove");

        // FEN serialization: exact expected string, and exact suffix.
        assert_eq!(&after.to_fen(), expected_fen, "FEN after {}", case.uci);
        assert!(after.to_fen().ends_with(case.expected_fen_suffix));
        // The exported FEN re-parses to the identical board.
        assert_eq!(ChessBoard::from_fen(&after.to_fen()).unwrap(), after);

        // The source board is unchanged (immutable apply).
        assert_eq!(board.to_fen(), case.fen);
    }
}

#[test]
fn engine_castling_encoding_is_not_accepted_as_public_move() {
    // The engine internally encodes castling as king-captures-rook
    // (e1h1); through the public API that is an ordinary (illegal here)
    // king move onto its own rook, never a castle.
    let board = ChessBoard::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    assert!(!board.is_legal_move(mv("e1h1")));
    assert!(!board.is_legal_move(mv("e1a1")));
}

// ---------------------------------------------------------------------
// Public-API is_in_check spot checks (full differential in unit tests)
// ---------------------------------------------------------------------

#[test]
fn public_is_in_check_pinned_and_blocked() {
    // Pinned black bishop d6 still attacks e5 (white king), and blocks
    // the rook a6 from checking the black king h6.
    let board = ChessBoard::from_fen("8/8/R2b3k/4K3/8/8/8/8 w - - 0 1").unwrap();
    assert!(board.is_in_check(ChessColor::White));
    assert!(!board.is_in_check(ChessColor::Black));

    // Blocker: pawn between rook and king removes the check.
    let blocked = ChessBoard::from_fen("k3r3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap();
    assert!(!blocked.is_in_check(ChessColor::White));
    let open = ChessBoard::from_fen("k3r3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    assert!(open.is_in_check(ChessColor::White));

    // Both colors as side to move: pawn checks.
    let b = ChessBoard::from_fen("4k3/8/8/8/8/8/3p4/4K3 w - - 0 1").unwrap();
    assert!(b.is_in_check(ChessColor::White));
    assert!(!b.is_in_check(ChessColor::Black));
    let b = ChessBoard::from_fen("4k3/3P4/8/8/8/8/8/4K3 b - - 0 1").unwrap();
    assert!(b.is_in_check(ChessColor::Black));
    assert!(!b.is_in_check(ChessColor::White));
}

// ---------------------------------------------------------------------
// Regression (discovered during Phase 1 M5): castling translation must
// be piece-aware. The engine encodes castling as "king captures rook"
// (e1h1/e1a1); a *non-king* piece on e1/e8 that can reach those squares
// (e.g. a promoted queen) must keep its ordinary moves untranslated.
// Before the fix, a queen on e1 produced duplicate e1c1/e1g1 entries
// (from mistranslated e1a1/e1h1) and lost the genuine e1a1/e1h1 moves.
// ---------------------------------------------------------------------

#[test]
fn non_king_back_rank_moves_are_not_translated_as_castling() {
    // White queen e1 (promoted), king h2; black king d8 out of the way.
    let board = ChessBoard::from_fen("3k4/8/8/8/8/8/7K/4Q3 w - - 0 1").unwrap();
    let legal = board.legal_moves();

    // No duplicate moves.
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for m in &legal {
        *counts.entry(m.to_uci_string()).or_default() += 1;
    }
    let dups: Vec<_> = counts.iter().filter(|(_, c)| **c > 1).collect();
    assert!(dups.is_empty(), "duplicate legal moves: {dups:?}");

    // The genuine queen moves to the back-rank corners exist exactly once.
    for uci in ["e1a1", "e1h1", "e1c1", "e1g1"] {
        assert_eq!(
            counts.get(uci),
            Some(&1),
            "queen move {uci} must appear exactly once"
        );
    }

    // Applying them lands the queen on the *public* destination, not on
    // the engine's castling rook square.
    let after_c1 = apply(&board, "e1c1");
    assert_eq!(
        after_c1.piece_at(sq("c1")),
        Some((ChessColor::White, ChessPiece::Queen))
    );
    assert_eq!(after_c1.piece_at(sq("a1")), None);
    let after_a1 = apply(&board, "e1a1");
    assert_eq!(
        after_a1.piece_at(sq("a1")),
        Some((ChessColor::White, ChessPiece::Queen))
    );
    assert_eq!(after_a1.piece_at(sq("c1")), None);
    let after_h1 = apply(&board, "e1h1");
    assert_eq!(
        after_h1.piece_at(sq("h1")),
        Some((ChessColor::White, ChessPiece::Queen))
    );
    assert_eq!(after_h1.piece_at(sq("g1")), None);

    // Black mirror: queen e8 with a8/h8 reachable.
    let board_b = ChessBoard::from_fen("4q3/8/8/8/k7/8/8/K7 b - - 0 1").unwrap();
    let legal_b = board_b.legal_moves();
    let mut counts_b: std::collections::HashMap<String, usize> = Default::default();
    for m in &legal_b {
        *counts_b.entry(m.to_uci_string()).or_default() += 1;
    }
    let dups_b: Vec<_> = counts_b.iter().filter(|(_, c)| **c > 1).collect();
    assert!(
        dups_b.is_empty(),
        "duplicate legal moves (black): {dups_b:?}"
    );
    for uci in ["e8a8", "e8h8", "e8c8", "e8g8"] {
        assert_eq!(counts_b.get(uci), Some(&1), "black queen move {uci}");
    }
    let after = apply(&board_b, "e8c8");
    assert_eq!(
        after.piece_at(sq("c8")),
        Some((ChessColor::Black, ChessPiece::Queen))
    );
    assert_eq!(after.piece_at(sq("a8")), None);
}
