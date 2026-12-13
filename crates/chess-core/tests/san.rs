//! SAN generation and parsing tests (Phase 1 Milestone 4).
//!
//! Expectations are independently known standard SAN strings (well-known
//! opening/mate sequences and hand-constructed disambiguation positions),
//! plus a movegen-agreement property: for every legal move in several
//! positions, `parse_san(to_san(mv)) == mv` and regeneration is stable.

use chess_core::{ChessBoard, ChessError, ChessMove, GameHistory};

fn board(fen: &str) -> ChessBoard {
    ChessBoard::from_fen(fen).unwrap_or_else(|e| panic!("FEN should be valid ({e}): {fen}"))
}

fn mv(uci: &str) -> ChessMove {
    ChessMove::parse_uci(uci).unwrap()
}

fn san(b: &ChessBoard, uci: &str) -> String {
    b.to_san(mv(uci)).unwrap()
}

fn parse(b: &ChessBoard, s: &str) -> ChessMove {
    b.parse_san(s)
        .unwrap_or_else(|e| panic!("SAN {s:?} should parse ({e})"))
}

/// Play a SAN sequence, asserting at every step that parsing the SAN
/// recovers a move whose generated SAN is exactly the input string.
fn play_san_sequence(initial: ChessBoard, sans: &[&str]) -> ChessBoard {
    let mut b = initial;
    for s in sans {
        let m = parse(&b, s);
        assert_eq!(b.to_san(m).unwrap(), *s, "regenerating SAN for {s:?}");
        b = b.apply(m).unwrap();
    }
    b
}

#[test]
fn opening_moves_both_colors() {
    let start = ChessBoard::new();
    for (uci, expected) in [
        ("e2e4", "e4"),
        ("d2d4", "d4"),
        ("g1f3", "Nf3"),
        ("b1c3", "Nc3"),
        ("e2e3", "e3"),
        ("a2a4", "a4"),
        ("h2h4", "h4"),
        ("b1a3", "Na3"),
    ] {
        assert_eq!(san(&start, uci), expected, "{uci}");
        assert_eq!(parse(&start, expected), mv(uci), "{expected}");
    }
    // Black replies: after 1.e4 it is Black to move from the same setup.
    let after_e4 = start.apply(mv("e2e4")).unwrap();
    for (uci, expected) in [
        ("e7e5", "e5"),
        ("g8f6", "Nf6"),
        ("b8c6", "Nc6"),
        ("d7d5", "d5"),
    ] {
        assert_eq!(san(&after_e4, uci), expected, "{uci}");
        assert_eq!(parse(&after_e4, expected), mv(uci), "{expected}");
    }
}

#[test]
fn pawn_and_piece_captures() {
    // White pawn captures diagonally.
    let b = board("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1");
    assert_eq!(san(&b, "e4d5"), "exd5");
    assert_eq!(parse(&b, "exd5"), mv("e4d5"));
    // Black pawn captures diagonally.
    let b = board("4k3/8/8/3p4/4P3/8/8/4K3 b - - 0 1");
    assert_eq!(san(&b, "d5e4"), "dxe4");
    assert_eq!(parse(&b, "dxe4"), mv("d5e4"));

    // Knight capture.
    let b = board("4k3/8/8/8/3p4/5N2/8/4K3 w - - 0 1");
    assert_eq!(san(&b, "f3d4"), "Nxd4");
    assert_eq!(parse(&b, "Nxd4"), mv("f3d4"));

    // Bishop capture.
    let b = board("4k3/8/8/8/3p4/2B5/8/4K3 w - - 0 1");
    assert_eq!(san(&b, "c3d4"), "Bxd4");

    // Rook capture.
    let b = board("4k3/8/8/p7/8/8/8/R3K3 w - - 0 1");
    assert_eq!(san(&b, "a1a5"), "Rxa5");

    // Queen capture.
    let b = board("4k3/8/8/3p4/8/8/8/3QK3 w - - 0 1");
    assert_eq!(san(&b, "d1d5"), "Qxd5");

    // King capture (undefended pawn on e2; White is in check).
    let b = board("4k3/8/8/8/8/8/4p3/4K3 w - - 0 1");
    assert_eq!(san(&b, "e1e2"), "Kxe2");
    assert_eq!(parse(&b, "Kxe2"), mv("e1e2"));

    // Black knight capture (Ruy Lopez motif).
    let b = board("4k3/8/5n2/8/4P3/8/8/4K3 b - - 0 1");
    assert_eq!(san(&b, "f6e4"), "Nxe4");
    assert_eq!(parse(&b, "Nxe4"), mv("f6e4"));
}

#[test]
fn en_passant_captures_both_colors() {
    // 1.e4 a6 2.e5 d5: exd6 is en passant.
    let b = play_san_sequence(ChessBoard::new(), &["e4", "a6", "e5", "d5"]);
    assert_eq!(san(&b, "e5d6"), "exd6");
    assert_eq!(parse(&b, "exd6"), mv("e5d6"));

    // Black en passant.
    let b = board("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1");
    assert_eq!(san(&b, "e4d3"), "exd3");
    assert_eq!(parse(&b, "exd3"), mv("e4d3"));

    // Pinned en-passant capture is illegal in both directions:
    // bxc6 e.p. would remove both rank-5 pawns and expose Ka5 to Rh5.
    let b = board("k7/8/8/KPp4r/8/8/8/8 w - c6 0 2");
    assert_eq!(
        b.to_san(mv("b5c6")),
        Err(ChessError::IllegalMove(mv("b5c6")))
    );
    assert!(b.parse_san("bxc6").is_err());
}

#[test]
fn castling_both_sides_both_colors() {
    let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    let b = board(fen);
    assert_eq!(san(&b, "e1g1"), "O-O");
    assert_eq!(san(&b, "e1c1"), "O-O-O");
    assert_eq!(parse(&b, "O-O"), mv("e1g1"));
    assert_eq!(parse(&b, "O-O-O"), mv("e1c1"));
    // Digit-zero synonyms are accepted on input.
    assert_eq!(parse(&b, "0-0"), mv("e1g1"));
    assert_eq!(parse(&b, "0-0-0"), mv("e1c1"));

    let b = board(&fen.replace(" w ", " b "));
    assert_eq!(san(&b, "e8g8"), "O-O");
    assert_eq!(san(&b, "e8c8"), "O-O-O");
    assert_eq!(parse(&b, "O-O"), mv("e8g8"));
    assert_eq!(parse(&b, "O-O-O"), mv("e8c8"));

    // Castling is blocked in the start position.
    let start = ChessBoard::new();
    assert!(start.parse_san("O-O").is_err());
    assert!(start.parse_san("O-O-O").is_err());

    // Castling through check is illegal (Rf2 attacks f1).
    let b = board("r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 0 1");
    assert!(b.parse_san("O-O").is_err());
    assert_eq!(
        b.to_san(mv("e1g1")),
        Err(ChessError::IllegalMove(mv("e1g1")))
    );
}

#[test]
fn castling_with_check_suffix() {
    // O-O puts Rf1 on the f-file checking Kf8 (king still has escapes).
    let b = board("5k2/8/8/8/8/8/8/4K2R w K - 0 1");
    assert_eq!(san(&b, "e1g1"), "O-O+");
    assert_eq!(parse(&b, "O-O+"), mv("e1g1"));
    assert_eq!(parse(&b, "O-O"), mv("e1g1")); // suffix optional on input
    assert!(b.parse_san("O-O#").is_err()); // not mate: suffix must be exact
}

#[test]
fn promotions_all_four_types() {
    // Black king d4 is not checked by any promotion from a8.
    let b = board("8/P7/8/8/3k4/8/8/K7 w - - 0 1");
    for (uci, expected) in [
        ("a7a8q", "a8=Q"),
        ("a7a8r", "a8=R"),
        ("a7a8b", "a8=B"),
        ("a7a8n", "a8=N"),
    ] {
        assert_eq!(san(&b, uci), expected, "{uci}");
        assert_eq!(parse(&b, expected), mv(uci), "{expected}");
    }
    // The promotion piece is mandatory: bare "a8" identifies no legal move.
    assert!(b.parse_san("a8").is_err());
}

#[test]
fn promotion_capture_and_black_promotions() {
    // Capture-promotion.
    let b = board("1r6/P7/8/8/3k4/8/8/K7 w - - 0 1");
    assert_eq!(san(&b, "a7b8q"), "axb8=Q");
    assert_eq!(parse(&b, "axb8=Q"), mv("a7b8q"));

    // Black promotion push: Qa1 checks Kh1 along rank 1 (escapes remain).
    let b = board("7k/8/8/8/8/8/p7/7K b - - 0 1");
    assert_eq!(san(&b, "a2a1q"), "a1=Q+");
    assert_eq!(parse(&b, "a1=Q+"), mv("a2a1q"));

    // Black capture-promotion.
    let b = board("7k/8/8/8/8/8/p5K1/1R6 b - - 0 1");
    assert_eq!(san(&b, "a2b1q"), "axb1=Q");
    assert_eq!(parse(&b, "axb1=Q"), mv("a2b1q"));
}

#[test]
fn promotion_suffixes_check_and_mate() {
    // Q and R on a8 check Kh8 along rank 8 (h7 is free); B and N do not.
    let b = board("7k/P7/8/8/8/8/8/K7 w - - 0 1");
    assert_eq!(san(&b, "a7a8q"), "a8=Q+");
    assert_eq!(san(&b, "a7a8r"), "a8=R+");
    assert_eq!(san(&b, "a7a8b"), "a8=B");
    assert_eq!(san(&b, "a7a8n"), "a8=N");
    assert_eq!(parse(&b, "a8=Q+"), mv("a7a8q"));
    assert!(b.parse_san("a8=Q#").is_err());

    // Mate: after a8=Q the king is checked along rank 8; Nf6 covers g8/h7
    // and the h6 pawn covers g7. Legal only because the pre-move position
    // gives no check (the pawn attacks b8, the knight attacks e8/g8/h7).
    let b = board("7k/P7/5N1P/8/8/8/8/K7 w - - 0 1");
    assert_eq!(san(&b, "a7a8q"), "a8=Q#");
    assert_eq!(parse(&b, "a8=Q#"), mv("a7a8q"));
    assert_eq!(parse(&b, "a8=Q"), mv("a7a8q")); // suffix optional on input
    assert!(b.parse_san("a8=Q+").is_err()); // mate is not marked '+'
}

#[test]
fn check_checkmate_and_discovered_check() {
    // Fool's mate: 1.f3 e5 2.g4 Qh4#
    let b = play_san_sequence(ChessBoard::new(), &["f3", "e5", "g4"]);
    assert_eq!(san(&b, "d8h4"), "Qh4#");
    assert_eq!(parse(&b, "Qh4#"), mv("d8h4"));

    // Scholar's mate: 1.e4 e5 2.Bc4 Nc6 3.Qh5 Nf6 4.Qxf7#
    let b = play_san_sequence(ChessBoard::new(), &["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6"]);
    assert_eq!(san(&b, "h5f7"), "Qxf7#");
    assert_eq!(parse(&b, "Qxf7#"), mv("h5f7"));

    // Back-rank mate.
    let b = board("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1");
    assert_eq!(san(&b, "a1a8"), "Ra8#");

    // Plain check (king has escapes).
    let b = board("4k3/8/8/8/8/8/8/4K2R w - - 0 1");
    assert_eq!(san(&b, "h1h8"), "Rh8+");

    // Discovered check: Be2 blocks Re1's e-file; Bd3 uncovers it.
    let b = board("4k3/8/8/8/8/8/4B3/4R2K w - - 0 1");
    assert_eq!(san(&b, "e2d3"), "Bd3+");
    assert_eq!(parse(&b, "Bd3+"), mv("e2d3"));
}

#[test]
fn file_disambiguation_knights() {
    // Knights c3 and e3 both reach d5: different files, same rank.
    let b = board("4k3/8/8/8/8/2N1N3/8/4K3 w - - 0 1");
    assert_eq!(san(&b, "c3d5"), "Ncd5");
    assert_eq!(san(&b, "e3d5"), "Ned5");
    assert_eq!(parse(&b, "Ncd5"), mv("c3d5"));
    assert_eq!(parse(&b, "Ned5"), mv("e3d5"));
    assert!(b.parse_san("Nd5").is_err()); // ambiguous
                                          // Over-disambiguation that still resolves uniquely is accepted.
    assert_eq!(parse(&b, "Nc3d5"), mv("c3d5"));
}

#[test]
fn rank_disambiguation_rooks() {
    // Rooks a1 and a5 both reach a3: same file, different ranks.
    let b = board("4k3/8/8/R7/8/8/8/R3K3 w - - 0 1");
    assert_eq!(san(&b, "a1a3"), "R1a3");
    assert_eq!(san(&b, "a5a3"), "R5a3");
    assert_eq!(parse(&b, "R1a3"), mv("a1a3"));
    assert_eq!(parse(&b, "R5a3"), mv("a5a3"));
    assert!(b.parse_san("Ra3").is_err()); // ambiguous
}

#[test]
fn full_file_and_rank_disambiguation() {
    // Four knights (b3, b5, f3, f5) all reach d4. Each target knight
    // shares its file with one rival and its rank with another, so
    // every move needs full file-and-rank disambiguation.
    let b = board("4k3/8/8/1N3N2/8/1N3N2/8/4K3 w - - 0 1");
    for (uci, expected) in [
        ("b3d4", "Nb3d4"),
        ("b5d4", "Nb5d4"),
        ("f3d4", "Nf3d4"),
        ("f5d4", "Nf5d4"),
    ] {
        assert_eq!(san(&b, uci), expected, "{uci}");
        assert_eq!(parse(&b, expected), mv(uci), "{expected}");
    }
    // Any partial disambiguation still leaves two candidates.
    assert!(b.parse_san("Nd4").is_err());
    assert!(b.parse_san("Nbd4").is_err());
    assert!(b.parse_san("N3d4").is_err());
}

#[test]
fn queens_three_way_disambiguation() {
    // Textbook triple: queens e4, h4, h1 all reach e1.
    // Qh4 shares its file with Qh1 and its rank with Qe4 -> full form.
    // Qe4 shares only a rank -> file form. Qh1 shares only a file -> rank form.
    let b = board("8/8/k7/8/4Q2Q/8/2K5/7Q w - - 0 1");
    assert_eq!(san(&b, "h4e1"), "Qh4e1");
    assert_eq!(san(&b, "e4e1"), "Qee1");
    assert_eq!(san(&b, "h1e1"), "Q1e1");
    assert_eq!(parse(&b, "Qh4e1"), mv("h4e1"));
    assert_eq!(parse(&b, "Qee1"), mv("e4e1"));
    assert_eq!(parse(&b, "Q1e1"), mv("h1e1"));
    assert!(b.parse_san("Qe1").is_err()); // three candidates
    assert!(b.parse_san("Qhe1").is_err()); // two h-file queens
    assert!(b.parse_san("Q4e1").is_err()); // two rank-4 queens
}

#[test]
fn ambiguous_san_rejected() {
    // Start position is unambiguous, but these crafted ones are not.
    let knights = board("4k3/8/8/8/8/2N1N3/8/4K3 w - - 0 1");
    let err = knights.parse_san("Nd5").unwrap_err();
    assert!(matches!(err, ChessError::InvalidSan(_)), "{err:?}");

    let rooks = board("4k3/8/8/R7/8/8/8/R3K3 w - - 0 1");
    assert!(rooks.parse_san("Ra3").is_err());

    let four = board("4k3/8/8/1N3N2/8/1N3N2/8/4K3 w - - 0 1");
    assert!(four.parse_san("Nd4").is_err());
}

#[test]
fn illegal_san_rejected() {
    let start = ChessBoard::new();
    for s in ["e5", "Ke2", "Qh5", "Nxe4", "O-O", "O-O-O", "Bxc4", "exd5"] {
        assert!(
            matches!(start.parse_san(s), Err(ChessError::InvalidSan(_))),
            "{s:?} should be rejected from the start position"
        );
    }
    // Opponent's piece: after 1.e4 it is Black to move, so White's
    // "Nf3" names no legal move here (while Black's "Nf6" does).
    let after_e4 = start.apply(mv("e2e4")).unwrap();
    assert!(after_e4.parse_san("Nf3").is_err());
    assert_eq!(parse(&after_e4, "Nf6"), mv("g8f6"));

    // Castling written as a king move is not SAN: only O-O names castling.
    let b = board("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1");
    assert!(b.parse_san("Kg1").is_err());
    assert!(b.parse_san("Kc1").is_err());

    // Generation rejects illegal moves with IllegalMove, unchanged board.
    assert_eq!(
        start.to_san(mv("e2e5")),
        Err(ChessError::IllegalMove(mv("e2e5")))
    );
    assert_eq!(
        start.to_san(mv("e7e5")),
        Err(ChessError::IllegalMove(mv("e7e5")))
    );
}

#[test]
fn malformed_san_rejected() {
    let start = ChessBoard::new();
    for s in [
        "", " ", "e9", "i4", "N", "Xf3", "Nf9", "e2e4", // UCI is not SAN
        "Nf3x", "pe4", "N+f3", "e4++", "Nf3!!!", // more than two annotation glyphs
        "xd5",    // capture marker with no origin file
        "o-o",    // lowercase castling letters
        "O-O-O-O", "a8Q", // promotion without '='
        "a8=P", "a8=K", "a8=q", // lowercase promotion piece
        "NF3",  // uppercase destination file
    ] {
        assert!(
            matches!(start.parse_san(s), Err(ChessError::InvalidSan(_))),
            "{s:?} should be malformed"
        );
    }
}

#[test]
fn utf8_input_is_never_panicked() {
    // Arbitrary valid UTF-8 input must be rejected as malformed, never
    // panic, even when it lands on a byte index that is not a character
    // boundary.
    let start = ChessBoard::new();

    let three_byte = "中"; // U+4E2D, 3 bytes
    let four_byte = "😀"; // U+1F600, 4 bytes

    let cases: Vec<String> = vec![
        three_byte.to_string(),
        four_byte.to_string(),
        format!("{three_byte}{three_byte}"),
        format!("N{three_byte}f3"),
        format!("e4{four_byte}"),
        format!("Nf3{four_byte}"),
        format!("Qh4#{three_byte}"),
        format!("Nf3!{four_byte}"),
        format!("Nf3?!?{three_byte}"),
        "e中4".to_string(),
        "中e4".to_string(),
        "O中O".to_string(),
        "a中=Q".to_string(),
    ];
    for s in &cases {
        assert!(
            matches!(start.parse_san(s), Err(ChessError::InvalidSan(_))),
            "{s:?} should be rejected as malformed, not panic"
        );
    }

    // Empty and very short malformed strings.
    for s in ["", " ", "中", "😀", "N", "é", "中 "] {
        assert!(
            matches!(start.parse_san(s), Err(ChessError::InvalidSan(_))),
            "{s:?} should be rejected as malformed, not panic"
        );
    }

    // Valid ASCII still works.
    assert_eq!(parse(&start, "e4"), mv("e2e4"));
    assert_eq!(parse(&start, "Nf3"), mv("g1f3"));
}

#[test]
fn suffix_must_be_correct_when_present() {
    // Rh8 is check, not mate.
    let b = board("4k3/8/8/8/8/8/8/4K2R w - - 0 1");
    assert_eq!(parse(&b, "Rh8+"), mv("h1h8"));
    assert_eq!(parse(&b, "Rh8"), mv("h1h8")); // absent suffix is accepted
    assert!(b.parse_san("Rh8#").is_err());

    // Qh4 is mate in the Fool's-mate position: '+' understates it.
    let b = play_san_sequence(ChessBoard::new(), &["f3", "e5", "g4"]);
    assert_eq!(parse(&b, "Qh4#"), mv("d8h4"));
    assert_eq!(parse(&b, "Qh4"), mv("d8h4"));
    assert!(b.parse_san("Qh4+").is_err());

    // Quiet moves take no suffix at all.
    let start = ChessBoard::new();
    assert!(start.parse_san("Nf3+").is_err());
    assert!(start.parse_san("Nf3#").is_err());
    assert!(start.parse_san("e4+").is_err());
    assert!(start.parse_san("e4#").is_err());
}

#[test]
fn capture_marker_must_match() {
    // Pawn capture requires 'x' and the origin file.
    let b = board("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1");
    assert_eq!(parse(&b, "exd5"), mv("e4d5"));
    assert!(b.parse_san("ed5").is_err());
    assert!(b.parse_san("d5").is_err());

    // Piece capture requires 'x'.
    let b = board("4k3/8/8/8/3p4/5N2/8/4K3 w - - 0 1");
    assert_eq!(parse(&b, "Nxd4"), mv("f3d4"));
    assert!(b.parse_san("Nd4").is_err());

    // Non-captures must not claim a capture.
    let start = ChessBoard::new();
    assert!(start.parse_san("Nxf3").is_err());
    assert!(start.parse_san("exe4").is_err());
}

#[test]
fn trailing_annotations_accepted_and_ignored() {
    // Decision (M4): 1-2 trailing !/? glyphs after the move (and after
    // any +/# suffix) are commentary annotations and are ignored.
    let start = ChessBoard::new();
    for s in ["Nf3!", "Nf3?", "Nf3!!", "Nf3??", "Nf3!?", "Nf3?!"] {
        assert_eq!(parse(&start, s), mv("g1f3"), "{s}");
    }
    for s in ["e4!", "e4?"] {
        assert_eq!(parse(&start, s), mv("e2e4"), "{s}");
    }
    let b = play_san_sequence(ChessBoard::new(), &["f3", "e5", "g4"]);
    assert_eq!(parse(&b, "Qh4#!"), mv("d8h4"));
    assert_eq!(parse(&b, "Qh4#?!"), mv("d8h4"));

    // Generation never emits annotations.
    assert_eq!(san(&start, "g1f3"), "Nf3");
}

#[test]
fn over_disambiguation_accepted_when_unique() {
    let start = ChessBoard::new();
    // Only the g1 knight can reach f3, so the extra file is harmless.
    assert_eq!(parse(&start, "Ngf3"), mv("g1f3"));
    assert_eq!(parse(&start, "Nb1c3"), mv("b1c3"));
    // But disambiguation naming a wrong origin resolves to nothing.
    assert!(start.parse_san("Nbf3").is_err());
}

#[test]
fn round_trip_well_known_games() {
    // Ruy Lopez, Morphy Defence fragment (standard published SAN).
    play_san_sequence(
        ChessBoard::new(),
        &[
            "e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7", "d4", "b5", "Bb3",
            "d5", "dxe5", "Be6",
        ],
    );
    // Fool's mate and Scholar's mate via their published SAN.
    play_san_sequence(ChessBoard::new(), &["f3", "e5", "g4", "Qh4#"]);
    play_san_sequence(
        ChessBoard::new(),
        &["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"],
    );
}

#[test]
fn round_trip_all_legal_moves_agree_with_movegen() {
    // Independent agreement check: the parser tokenizes SAN itself and
    // resolves it against legal move generation; the generator derives
    // disambiguation/suffixes from the position. Over every legal move
    // of varied positions they must be exact inverses.
    let positions = [
        ChessBoard::new().to_fen(),
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1".to_string(), // Kiwipete: castling, captures, checks
        "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1".to_string(),
        "8/P7/8/8/3k4/8/8/K7 w - - 0 1".to_string(), // promotions
        "1r6/P7/8/8/3k4/8/8/K7 w - - 0 1".to_string(), // capture-promotions
        "8/8/k7/8/4Q2Q/8/2K5/7Q w - - 0 1".to_string(), // queen disambiguation
        "4k3/8/8/1N3N2/8/1N3N2/8/4K3 w - - 0 1".to_string(), // knight disambiguation
        "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1".to_string(), // en passant available
    ];
    let mut total = 0usize;
    for fen in &positions {
        let b = board(fen);
        let legal = b.legal_moves();
        if fen.starts_with("rnbqkbnr") {
            assert_eq!(legal.len(), 20);
        }
        for m in legal {
            total += 1;
            let s = b.to_san(m).unwrap();
            let parsed = b
                .parse_san(&s)
                .unwrap_or_else(|e| panic!("generated SAN {s:?} for {m} must parse ({e})"));
            assert_eq!(parsed, m, "round trip via {s:?} in {fen}");
            assert_eq!(b.to_san(parsed).unwrap(), s, "stable regeneration of {s:?}");
        }
    }
    assert!(
        total >= 20 + 48,
        "expected startpos + Kiwipete coverage, got {total}"
    );
}

#[test]
fn history_san_helpers() {
    // Fool's mate played as UCI into a GameHistory.
    let mut history = GameHistory::new(ChessBoard::new());
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        history.apply_move(mv(uci)).unwrap();
    }
    assert_eq!(history.san_at(0).as_deref(), Some("f3"));
    assert_eq!(history.san_at(1).as_deref(), Some("e5"));
    assert_eq!(history.san_at(3).as_deref(), Some("Qh4#"));
    assert_eq!(history.san_at(4), None);
    assert_eq!(history.san_moves(), ["f3", "e5", "g4", "Qh4#"]);

    // SAN is taken from the pre-move position: disambiguation reflects
    // the knights' origins at ply 0, not the resulting position.
    let pos = board("4k3/8/8/8/8/2N1N3/8/4K3 w - - 0 1");
    let mut history = GameHistory::new(pos);
    history.apply_move(mv("c3d5")).unwrap();
    assert_eq!(history.san_at(0).as_deref(), Some("Ncd5"));

    // Parse SAN against the history's current position and apply it.
    let mut history = GameHistory::new(ChessBoard::new());
    for s in ["e4", "e5", "Nf3", "Nc6", "Bb5"] {
        let m = history.current_position().parse_san(s).unwrap();
        history.apply_move(m).unwrap();
    }
    assert_eq!(history.san_moves(), ["e4", "e5", "Nf3", "Nc6", "Bb5"]);
    assert_eq!(history.validate(), Ok(()));
}
