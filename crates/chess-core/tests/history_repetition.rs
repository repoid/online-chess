//! Phase 1 M2: project-owned repetition identity and `GameHistory`,
//! exercised only through the public `chess_core` API.
//!
//! The engine-differential half of the seeded coverage (project key
//! equality vs the internal engine's FIDE position equality) lives in
//! the crate's unit tests (`history::tests`), which can reach the
//! engine; this file proves the identity rules, history counting,
//! reconstruction, and validation behavior for external callers.

use chess_core::{
    ChessBoard, ChessCastleRights, ChessColor, ChessError, ChessMove, ChessPiece, ChessSquare,
    GameHistory, RepetitionKey,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn sq(name: &str) -> ChessSquare {
    ChessSquare::parse(name).unwrap()
}

fn mv(uci: &str) -> ChessMove {
    ChessMove::parse_uci(uci).unwrap()
}

fn board(fen: &str) -> ChessBoard {
    ChessBoard::from_fen(fen).unwrap()
}

fn key_of(fen: &str) -> RepetitionKey {
    board(fen).repetition_key()
}

fn hash_of(key: &RepetitionKey) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// Every stored count must equal a brute-force recount of the keys.
fn assert_counts_match_brute_force(history: &GameHistory) {
    for key in history.repetition_keys() {
        let brute = history
            .repetition_keys()
            .iter()
            .filter(|k| *k == key)
            .count();
        assert_eq!(history.count_of(key), brute, "count for key {key:?}");
    }
    assert_eq!(
        history.repetitions_of_current(),
        history.count_of(&history.current_key())
    );
    let brute_current = history
        .repetition_keys()
        .iter()
        .filter(|k| **k == history.current_key())
        .count();
    assert_eq!(history.repetitions_of_current(), brute_current);
}

fn assert_lengths(history: &GameHistory) {
    assert_eq!(history.positions().len(), history.ply() + 1);
    assert_eq!(history.position_count(), history.ply() + 1);
    assert_eq!(history.repetition_keys().len(), history.ply() + 1);
    assert_eq!(history.moves().len(), history.ply());
    assert_eq!(
        history.current_position(),
        history.position_at(history.ply()).unwrap()
    );
    assert_eq!(
        history.current_key(),
        history.key_at(history.ply()).unwrap()
    );
    assert_eq!(
        history.current_key(),
        RepetitionKey::from_board(history.current_position())
    );
}

// ---------------------------------------------------------------------
// Repetition identity: counters, side to move, castling rights
// ---------------------------------------------------------------------

#[test]
fn counters_only_difference_has_equal_keys() {
    // Halfmove/fullmove only (including an uncapped halfmove > 100):
    // keys equal, hashes equal, same_position true, but the boards are
    // not structurally equal.
    let cases = [
        (
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - - 37 12",
        ),
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        ),
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 99 77",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 77",
        ),
    ];
    for (fen_a, fen_b) in cases {
        let a = board(fen_a);
        let b = board(fen_b);
        assert_ne!(
            a, b,
            "structural equality includes counters: {fen_a} vs {fen_b}"
        );
        assert!(a.same_position(&b), "same_position: {fen_a} vs {fen_b}");
        assert_eq!(a.repetition_key(), b.repetition_key());
        assert_eq!(hash_of(&a.repetition_key()), hash_of(&b.repetition_key()));
        // from_board and the board method agree.
        assert_eq!(
            RepetitionKey::from_board(&a),
            b.repetition_key(),
            "from_board agrees: {fen_a} vs {fen_b}"
        );
    }
}

#[test]
fn side_to_move_difference_has_unequal_keys() {
    let white = key_of("4k3/8/8/8/8/8/8/4K3 w - - 0 1");
    let black = key_of("4k3/8/8/8/8/8/8/4K3 b - - 0 1");
    assert_ne!(white, black);
    assert_eq!(white.side_to_move(), ChessColor::White);
    assert_eq!(black.side_to_move(), ChessColor::Black);
    assert!(!board("4k3/8/8/8/8/8/8/4K3 w - - 0 1")
        .same_position(&board("4k3/8/8/8/8/8/8/4K3 b - - 0 1")));
}

#[test]
fn castling_rights_difference_has_unequal_keys() {
    let placement = "r3k2r/8/8/8/8/8/8/R3K2R w {rights} - 0 1";
    let all = key_of(&placement.replace("{rights}", "KQkq"));
    let kingside_only = key_of(&placement.replace("{rights}", "Kk"));
    let none = key_of(&placement.replace("{rights}", "-"));
    assert_ne!(all, kingside_only);
    assert_ne!(all, none);
    assert_ne!(kingside_only, none);
    assert_eq!(
        all.castling_rights(),
        ChessCastleRights {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    );
    assert_eq!(
        kingside_only.castling_rights(),
        ChessCastleRights {
            white_kingside: true,
            white_queenside: false,
            black_kingside: true,
            black_queenside: false,
        }
    );

    // Rights held but castling currently unplayable (the black rook on
    // f2 attacks f1, so O-O is illegal right now) still count: the
    // identity carries the rights themselves, not current castlability.
    let blocked = board("r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 0 1");
    assert!(blocked.castling_rights().white_kingside);
    assert!(
        !blocked.is_legal_move(mv("e1g1")),
        "O-O through check is illegal here"
    );
    let blocked_counters = board("r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 44 9");
    assert_eq!(blocked.repetition_key(), blocked_counters.repetition_key());
    let blocked_no_rights = board("r3k2r/8/8/8/8/8/5r2/R3K2R w - - 0 1");
    assert_ne!(blocked.repetition_key(), blocked_no_rights.repetition_key());
}

#[test]
fn key_components_match_the_board() {
    // Reachable position with a legal en-passant capture and rights.
    let mut position = ChessBoard::new();
    for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
        position = position.apply(mv(uci)).unwrap();
    }
    let key = position.repetition_key();
    assert_eq!(key.side_to_move(), ChessColor::White);
    assert_eq!(key.castling_rights(), position.castling_rights());
    assert_eq!(key.effective_en_passant(), Some(sq("d6")));
    assert_eq!(key.placement().len(), 64);
    for rank in 0..8u8 {
        for file in 0..8u8 {
            let square = ChessSquare::new(file, rank).unwrap();
            assert_eq!(
                key.piece_at(square),
                position.piece_at(square),
                "placement at {square}"
            );
            assert_eq!(
                key.placement()[square_index(file, rank)],
                position.piece_at(square),
                "placement indexing at {square}"
            );
        }
    }
    // a1 index 0 = white rook in the start position; h8 index 63 =
    // black rook.
    let start_key = ChessBoard::new().repetition_key();
    assert_eq!(
        start_key.placement()[0],
        Some((ChessColor::White, ChessPiece::Rook))
    );
    assert_eq!(
        start_key.placement()[63],
        Some((ChessColor::Black, ChessPiece::Rook))
    );
    assert_eq!(start_key.effective_en_passant(), None);
}

fn square_index(file: u8, rank: u8) -> usize {
    (rank * 8 + file) as usize
}

// ---------------------------------------------------------------------
// Repetition identity: en passant
// ---------------------------------------------------------------------

#[test]
fn raw_en_passant_without_legal_capture_is_ignored() {
    // After a double push (e2e4) the raw target e3 is set, but no
    // black pawn stands on d4/f4 to capture en passant: the target
    // must not distinguish the identity.
    let with_raw = board("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1");
    assert_eq!(
        with_raw.en_passant(),
        Some(sq("e3")),
        "raw target is present"
    );
    assert_eq!(with_raw.repetition_key().effective_en_passant(), None);
    let without = board("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 4 3");
    assert_eq!(with_raw.repetition_key(), without.repetition_key());
    assert!(with_raw.same_position(&without));
}

#[test]
fn legal_en_passant_distinguishes_identity_for_both_colors() {
    // White to move: e5 pawn can capture the just-double-pushed d5
    // pawn en passant on d6.
    let white_moves = board("rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3");
    assert_eq!(white_moves.en_passant(), Some(sq("d6")));
    assert!(white_moves.is_legal_move(mv("e5d6")));
    assert_eq!(
        white_moves.repetition_key().effective_en_passant(),
        Some(sq("d6"))
    );
    let white_no_ep = board("rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq - 4 5");
    assert_ne!(white_moves.repetition_key(), white_no_ep.repetition_key());
    assert!(!white_moves.same_position(&white_no_ep));

    // Same distinction reached by legal play from the start position.
    let mut reached = ChessBoard::new();
    for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
        reached = reached.apply(mv(uci)).unwrap();
    }
    assert_eq!(
        reached.repetition_key(),
        key_of("rnbqkbnr/1pp1pppp/p7/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3")
    );
    assert_ne!(
        reached.repetition_key(),
        key_of("rnbqkbnr/1pp1pppp/p7/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq - 4 5")
    );
    assert_eq!(reached.en_passant(), Some(sq("d6")));

    // Black to move: e4 pawn can capture the just-double-pushed d4
    // pawn en passant on d3.
    let black_moves = board("rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq d3 0 2");
    assert_eq!(black_moves.en_passant(), Some(sq("d3")));
    assert!(black_moves.is_legal_move(mv("e4d3")));
    assert_eq!(
        black_moves.repetition_key().effective_en_passant(),
        Some(sq("d3"))
    );
    let black_no_ep = board("rnbqkbnr/pppp1ppp/8/8/3Pp3/8/PPP1PPPP/RNBQKBNR b KQkq - 4 7");
    assert_ne!(black_moves.repetition_key(), black_no_ep.repetition_key());
}

#[test]
fn pinned_en_passant_is_ignored_horizontal_pin() {
    // White pawn b5 could pseudo-legally capture c6 en passant, but
    // both pawns leave rank 5 and expose the white king on a5 to the
    // rook on h5: the capture is illegal, so the raw target must not
    // distinguish the identity.
    let pinned = board("k7/8/8/KPp4r/8/8/8/8 w - c6 0 2");
    assert_eq!(pinned.en_passant(), Some(sq("c6")), "raw target is present");
    assert!(
        !pinned.is_legal_move(mv("b5c6")),
        "pinned en-passant capture must be illegal"
    );
    assert_eq!(pinned.repetition_key().effective_en_passant(), None);
    let no_ep = board("k7/8/8/KPp4r/8/8/8/8 w - - 0 2");
    assert_eq!(pinned.repetition_key(), no_ep.repetition_key());
    assert!(pinned.same_position(&no_ep));
}

#[test]
fn pinned_en_passant_is_ignored_vertical_pin() {
    // White pawn e5 is pinned to the white king e1 by the rook on e8
    // along the e-file: capturing d6 en passant leaves the file and
    // is illegal, so the raw target is ignored for identity.
    let pinned = board("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2");
    assert_eq!(pinned.en_passant(), Some(sq("d6")), "raw target is present");
    assert!(
        !pinned.is_legal_move(mv("e5d6")),
        "file-pinned en-passant capture must be illegal"
    );
    assert_eq!(pinned.repetition_key().effective_en_passant(), None);
    let no_ep = board("k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 2");
    assert_eq!(pinned.repetition_key(), no_ep.repetition_key());
    assert!(pinned.same_position(&no_ep));
}

// ---------------------------------------------------------------------
// GameHistory: initial ply, apply, counting, cycles
// ---------------------------------------------------------------------

const KNIGHT_CYCLE: [&str; 4] = ["g1f3", "g8f6", "f3g1", "f6g8"];

#[test]
fn history_records_initial_position_at_ply_zero() {
    let initial = ChessBoard::new();
    let history = GameHistory::new(initial.clone());
    assert_eq!(history.ply(), 0);
    assert_eq!(history.position_count(), 1);
    assert!(history.moves().is_empty());
    assert_eq!(history.initial_position(), &initial);
    assert_eq!(history.current_position(), &initial);
    assert_eq!(history.position_at(0), Some(&initial));
    assert_eq!(history.position_at(1), None);
    assert_eq!(history.key_at(0), Some(initial.repetition_key()));
    assert_eq!(history.key_at(1), None);
    assert_eq!(history.current_key(), initial.repetition_key());
    assert_eq!(history.repetitions_of_current(), 1);
    assert_eq!(history.count_of(&initial.repetition_key()), 1);
    assert_eq!(
        history.count_of(&board("4k3/8/8/8/8/8/8/4K3 w - - 0 1").repetition_key()),
        0,
        "a key outside this history counts zero"
    );
    assert_lengths(&history);
    assert_eq!(history.validate(), Ok(()));

    // Default history is the standard starting position at ply 0.
    let default_history = GameHistory::default();
    assert_eq!(default_history.initial_position(), &ChessBoard::new());
    assert_eq!(default_history.validate(), Ok(()));
}

#[test]
fn each_applied_move_adds_one_position_and_counts_are_correct() {
    let mut history = GameHistory::new(ChessBoard::new());
    // Two full knight cycles: initial key occurs at plies 0, 4, 8.
    for _cycle in 0..2 {
        for uci in KNIGHT_CYCLE {
            history.apply_move(mv(uci)).unwrap();
            assert_lengths(&history);
            assert_counts_match_brute_force(&history);
            assert_eq!(history.validate(), Ok(()));
        }
    }
    assert_eq!(history.ply(), 8);
    assert_eq!(history.repetitions_of_current(), 3);
}

#[test]
fn repeated_cycles_reach_threefold_and_fivefold_counts() {
    let mut history = GameHistory::new(ChessBoard::new());
    let initial_key = history.current_key();
    // Occurrence counts of the start position after each full cycle.
    for expected_count in 2..=5usize {
        for uci in KNIGHT_CYCLE {
            history.apply_move(mv(uci)).unwrap();
            assert_counts_match_brute_force(&history);
        }
        assert_eq!(
            history.repetitions_of_current(),
            expected_count,
            "start position after cycle to {} occurrences",
            expected_count
        );
        assert_eq!(history.count_of(&initial_key), expected_count);
        assert_eq!(history.current_key(), initial_key);
        assert_eq!(history.validate(), Ok(()));
    }
    assert_eq!(history.ply(), 16);
    // Intermediate keys recur once per completed cycle (4 times for
    // plies 1..3, which have no initial occurrence), while the start
    // position key additionally occurs at ply 0 (5 times total).
    assert_eq!(
        history.count_of(&history.key_at(0).unwrap()),
        5,
        "ply 0 key"
    );
    for ply in 1..4 {
        assert_eq!(
            history.count_of(&history.key_at(ply).unwrap()),
            4,
            "ply {ply} key"
        );
    }
}

#[test]
fn rook_shuttle_restoring_placement_loses_repetition() {
    // The h1/h8 rooks shuttle out and back: placement and side to
    // move are restored, but castling rights were lost by moving, so
    // the restored position is *not* a repetition of the initial one.
    let initial_fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    let mut history = GameHistory::new(board(initial_fen));
    let initial_key = history.current_key();
    for uci in ["h1h2", "h8h7", "h2h1", "h7h8"] {
        history.apply_move(mv(uci)).unwrap();
        assert_counts_match_brute_force(&history);
    }
    let current = history.current_position();
    // Placement restored: identical piece on every square.
    for rank in 0..8u8 {
        for file in 0..8u8 {
            let square = ChessSquare::new(file, rank).unwrap();
            assert_eq!(
                current.piece_at(square),
                board(initial_fen).piece_at(square),
                "placement restored at {square}"
            );
        }
    }
    assert_eq!(current.side_to_move(), ChessColor::White);
    assert_eq!(
        current.castling_rights(),
        ChessCastleRights {
            white_kingside: false,
            white_queenside: true,
            black_kingside: false,
            black_queenside: true,
        }
    );
    assert_ne!(history.current_key(), initial_key);
    assert_eq!(history.repetitions_of_current(), 1);
    assert_eq!(history.count_of(&initial_key), 1);
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn snapshots_preserve_uncapped_halfmove_while_keys_ignore_it() {
    let mut history = GameHistory::new(ChessBoard::new());
    for uci in KNIGHT_CYCLE {
        history.apply_move(mv(uci)).unwrap();
    }
    // Snapshot counters: ply 0 = 0/1, ply 4 = 4/3 (quiet moves only;
    // fullmove increments after each Black move).
    assert_eq!(history.position_at(0).unwrap().halfmove_clock(), 0);
    assert_eq!(history.position_at(0).unwrap().fullmove_number(), 1);
    assert_eq!(history.position_at(1).unwrap().halfmove_clock(), 1);
    assert_eq!(history.position_at(4).unwrap().halfmove_clock(), 4);
    assert_eq!(history.position_at(4).unwrap().fullmove_number(), 3);
    assert!(history.position_at(4).unwrap().to_fen().ends_with(" 4 3"));
    // Structurally different boards, identical repetition keys.
    assert_ne!(
        history.position_at(4).unwrap(),
        history.position_at(0).unwrap()
    );
    assert_eq!(history.key_at(4), history.key_at(0));

    // Above the engine's internal cap: snapshots from a high-halfmove
    // FEN keep counting 149 -> 150 across the history. (M3 update:
    // the seventy-five-move automatic draw ends the game at 150, so
    // the next move is rejected; M2's 151 expectation is superseded
    // by the termination semantics.)
    let mut high =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 149 77")
            .unwrap();
    high.apply_move(mv("g1f3")).unwrap();
    assert_eq!(high.position_at(0).unwrap().halfmove_clock(), 149);
    assert_eq!(high.position_at(1).unwrap().halfmove_clock(), 150);
    assert!(high.position_at(1).unwrap().to_fen().ends_with(" 150 77"));
    assert_eq!(
        high.apply_move(mv("g8f6")),
        Err(ChessError::GameAlreadyOver),
        "seventy-five-move automatic draw ends the game at 150"
    );
    assert_eq!(high.ply(), 1);
    assert_eq!(high.validate(), Ok(()));
}

#[test]
fn illegal_move_does_not_mutate_history() {
    let mut history = GameHistory::new(ChessBoard::new());
    history.apply_move(mv("g1f3")).unwrap();
    history.apply_move(mv("g8f6")).unwrap();

    let moves_before: Vec<ChessMove> = history.moves().to_vec();
    let positions_before: Vec<ChessBoard> = history.positions().to_vec();
    let keys_before: Vec<RepetitionKey> = history.repetition_keys().to_vec();
    let counts_before: Vec<usize> = keys_before.iter().map(|k| history.count_of(k)).collect();
    let fen_before = history.current_position().to_fen();

    // Illegal now (White to move, Nf3/Nf6 developed): too-far pawn
    // push, move by the wrong color (f6 pawn? g8 knight already went
    // to f6; "g8f6" again has no piece), and a null-shaped move.
    for uci in ["e2e5", "g8f6", "f3f3", "e7e5"] {
        let illegal = mv(uci);
        assert_eq!(
            history.apply_move(illegal),
            Err(ChessError::IllegalMove(illegal)),
            "{uci} must be rejected as illegal"
        );
        assert_eq!(
            history.moves(),
            moves_before.as_slice(),
            "moves after {uci}"
        );
        assert_eq!(
            history.positions(),
            positions_before.as_slice(),
            "positions after {uci}"
        );
        assert_eq!(
            history.repetition_keys(),
            keys_before.as_slice(),
            "keys after {uci}"
        );
        assert_eq!(history.ply(), 2);
        assert_eq!(history.current_position().to_fen(), fen_before);
        for (key, expected) in keys_before.iter().zip(&counts_before) {
            assert_eq!(history.count_of(key), *expected, "count after {uci}");
        }
        assert_eq!(history.validate(), Ok(()));
    }
}

// ---------------------------------------------------------------------
// Reconstruction
// ---------------------------------------------------------------------

#[test]
fn reconstruction_from_standard_start_matches_live_history() {
    let opening = [
        "e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6", "e1g1",
    ];
    let moves: Vec<ChessMove> = opening.iter().map(|u| mv(u)).collect();

    let mut live = GameHistory::new(ChessBoard::new());
    for move_ in &moves {
        live.apply_move(*move_).unwrap();
    }

    let reconstructed = GameHistory::reconstruct(ChessBoard::new(), &moves).unwrap();
    assert_eq!(reconstructed, live);
    assert_eq!(reconstructed.moves(), moves.as_slice());
    assert_eq!(reconstructed.validate(), Ok(()));
    assert_lengths(&reconstructed);
    assert_counts_match_brute_force(&reconstructed);

    // position_at(i) is exactly the board obtained by replaying the
    // first i moves by hand through the immutable board API.
    let mut expected = ChessBoard::new();
    assert_eq!(reconstructed.position_at(0), Some(&expected));
    for (index, move_) in moves.iter().enumerate() {
        expected = expected.apply(*move_).unwrap();
        assert_eq!(reconstructed.position_at(index + 1), Some(&expected));
    }

    // Empty reconstruction is the ply-0 history.
    let empty = GameHistory::reconstruct(ChessBoard::new(), &[]).unwrap();
    assert_eq!(empty, GameHistory::new(ChessBoard::new()));
}

#[test]
fn reconstruction_from_fen_position() {
    // (M3 update: play stops at the 150-halfmove automatic draw, so
    // this reconstruction ends exactly at 150; a separate pawn-move
    // reconstruction from the same FEN covers the counter reset.)
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 148 77";
    let moves = [mv("g1f3"), mv("g8f6")];
    let history = GameHistory::reconstruct_from_fen(fen, &moves).unwrap();

    assert_eq!(history.initial_position(), &board(fen));
    assert_eq!(history.position_at(0).unwrap().to_fen(), fen);
    assert_eq!(history.position_at(0).unwrap().halfmove_clock(), 148);
    assert_eq!(history.position_at(1).unwrap().halfmove_clock(), 149);
    assert_eq!(history.position_at(1).unwrap().fullmove_number(), 77);
    assert_eq!(history.position_at(2).unwrap().halfmove_clock(), 150);
    assert_eq!(history.position_at(2).unwrap().fullmove_number(), 78);
    assert_eq!(history.current_position(), history.position_at(2).unwrap());
    assert_eq!(history.validate(), Ok(()));
    assert_counts_match_brute_force(&history);

    // Reconstructing past the 150-halfmove automatic draw rejects
    // the extra move at its ply.
    let past_terminal = [mv("g1f3"), mv("g8f6"), mv("e2e4")];
    assert_eq!(
        GameHistory::reconstruct_from_fen(fen, &past_terminal),
        Err(ChessError::IllegalMoveAtPly {
            ply: 2,
            mv: mv("e2e4")
        })
    );

    // A pawn move resets the snapshot counter.
    let pawn_reset = GameHistory::reconstruct_from_fen(fen, &[mv("e2e4")]).unwrap();
    assert_eq!(pawn_reset.ply(), 1);
    assert_eq!(pawn_reset.position_at(1).unwrap().halfmove_clock(), 0);
    assert_eq!(pawn_reset.validate(), Ok(()));

    // reconstruct(initial_board, moves) agrees with the FEN form.
    let by_board = GameHistory::reconstruct(board(fen), &moves).unwrap();
    assert_eq!(by_board, history);

    // History starting from a mid-game FEN (Kiwipete) reconstructs too.
    let kiwipete = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    let from_kiwipete =
        GameHistory::reconstruct_from_fen(kiwipete, &[mv("e1g1"), mv("e8c8")]).unwrap();
    assert_eq!(from_kiwipete.initial_position(), &board(kiwipete));
    assert_eq!(from_kiwipete.ply(), 2);
    assert_eq!(from_kiwipete.validate(), Ok(()));
}

#[test]
fn fen_history_starts_a_new_known_history_at_the_supplied_position() {
    // This FEN is the start position with halfmove clock 4, as a
    // caller might supply it after an (unknown here) knight shuttle.
    // The history must count it once at ply 0; repetitions before the
    // supplied FEN are not invented.
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 4 3";
    let mut history = GameHistory::from_fen(fen).unwrap();
    assert_eq!(history.initial_position(), &board(fen));
    assert_eq!(history.repetitions_of_current(), 1);
    assert_eq!(history.count_of(&board(fen).repetition_key()), 1);

    // One full shuttle cycle after the FEN boundary: this is the
    // second known occurrence, not the third.
    for uci in KNIGHT_CYCLE {
        history.apply_move(mv(uci)).unwrap();
    }
    assert_eq!(history.current_key(), history.key_at(0).unwrap());
    assert_eq!(history.repetitions_of_current(), 2);
    assert_eq!(history.validate(), Ok(()));
}

#[test]
fn reconstruction_rejects_illegal_moves_and_reports_the_failing_ply() {
    // Illegal first move: attempted from ply 0.
    let first = GameHistory::reconstruct(ChessBoard::new(), &[mv("e2e5")]);
    assert_eq!(
        first,
        Err(ChessError::IllegalMoveAtPly {
            ply: 0,
            mv: mv("e2e5")
        })
    );

    // Legal, legal, then illegal (null-shaped Nf3-f3): ply 2.
    let moves = [mv("g1f3"), mv("g8f6"), mv("f3f3")];
    let third = GameHistory::reconstruct(ChessBoard::new(), &moves);
    assert_eq!(
        third,
        Err(ChessError::IllegalMoveAtPly {
            ply: 2,
            mv: mv("f3f3")
        })
    );
    assert!(third.unwrap_err().to_string().contains("ply 2"));

    // Move after checkmate: attempted from ply 4, no legal moves exist.
    let mate_line = [mv("f2f3"), mv("e7e5"), mv("g2g4"), mv("d8h4"), mv("e1e2")];
    let after_mate = GameHistory::reconstruct(ChessBoard::new(), &mate_line);
    assert_eq!(
        after_mate,
        Err(ChessError::IllegalMoveAtPly {
            ply: 4,
            mv: mv("e1e2")
        })
    );

    // The FEN form reports the ply the same way (White moving again
    // on Black's turn is illegal at ply 1).
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let fen_illegal = GameHistory::reconstruct_from_fen(fen, &[mv("e2e4"), mv("e4e5")]);
    assert_eq!(
        fen_illegal,
        Err(ChessError::IllegalMoveAtPly {
            ply: 1,
            mv: mv("e4e5")
        })
    );

    // An invalid FEN is InvalidFen; no history is constructed.
    assert!(matches!(
        GameHistory::reconstruct_from_fen("not a fen", &[]),
        Err(ChessError::InvalidFen(_))
    ));
    assert!(matches!(
        GameHistory::from_fen("not a fen"),
        Err(ChessError::InvalidFen(_))
    ));
}

// ---------------------------------------------------------------------
// Seeded playouts (public-API invariants; engine differential in unit tests)
// ---------------------------------------------------------------------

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

fn seeded_playout(seed: u64, initial: ChessBoard, max_plies: usize) {
    let mut history = GameHistory::new(initial);
    let mut rng = XorShift64::new(seed);
    for step in 0..max_plies {
        // M3: play stops at any terminal status (mate, stalemate,
        // dead position, fivefold/75-move automatic draws).
        if history.game_status().is_terminal() {
            break;
        }
        let legal = history.current_position().legal_moves();
        if legal.is_empty() {
            break;
        }
        let mv = legal[(rng.next_u64() % legal.len() as u64) as usize];
        history.apply_move(mv).unwrap();
        assert_lengths(&history);
        assert_counts_match_brute_force(&history);
        if step % 25 == 0 || step + 1 == max_plies {
            assert_eq!(history.validate(), Ok(()), "seed {seed} step {step}");
        }
    }
    assert!(history.ply() > 0, "playout must make progress");
    assert_eq!(history.validate(), Ok(()));
    // Every snapshot survives a FEN round-trip structurally,
    // including its uncapped halfmove clock.
    for snapshot in history.positions() {
        assert_eq!(
            ChessBoard::from_fen(&snapshot.to_fen()).unwrap(),
            *snapshot,
            "FEN round-trip for {}",
            snapshot.to_fen()
        );
    }
}

#[test]
fn seeded_playouts_maintain_history_invariants() {
    for seed in [11u64, 222, 3_333, 44_444] {
        seeded_playout(seed, ChessBoard::new(), 150);
    }
    let kiwipete = board("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
    for seed in [55u64, 666] {
        seeded_playout(seed, kiwipete.clone(), 150);
    }
    // Playouts starting from a position with a legal en-passant
    // capture available.
    let mut ep_position = ChessBoard::new();
    for uci in ["e2e4", "a7a6", "e4e5", "d7d5"] {
        ep_position = ep_position.apply(mv(uci)).unwrap();
    }
    assert_eq!(
        ep_position.repetition_key().effective_en_passant(),
        Some(sq("d6"))
    );
    seeded_playout(77, ep_position, 120);
}
