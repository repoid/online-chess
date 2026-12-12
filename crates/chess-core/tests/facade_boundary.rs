//! Strengthened facade-boundary test (Phase 1 amendment C).
//!
//! This integration test can only use the public `chess_core` API: the
//! internal engine crate is not a dev-dependency of this test crate, so
//! any public signature that leaked an engine type in a position where
//! callers must name it would fail to compile here. On top of that, the
//! tests assert concrete project-owned type identities via `type_name`
//! (the previous boundary test merely checked assignability, which does
//! not detect leakage) and exercise a full public workflow with
//! concrete expected values.

use chess_core::{
    ChessBoard, ChessCastleRights, ChessColor, ChessError, ChessMove, ChessPiece, ChessSquare,
    GameState, PositionStatus, PromotionPiece,
};
use std::any::{type_name, type_name_of_val};

#[test]
fn public_type_identities_contain_no_engine_types() {
    for name in [
        type_name::<ChessBoard>(),
        type_name::<ChessSquare>(),
        type_name::<ChessMove>(),
        type_name::<ChessColor>(),
        type_name::<ChessPiece>(),
        type_name::<PromotionPiece>(),
        type_name::<PositionStatus>(),
        type_name::<ChessCastleRights>(),
        type_name::<ChessError>(),
        type_name::<GameState>(),
    ] {
        assert!(
            !name.contains("cozy"),
            "public type `{name}` appears to leak the internal engine"
        );
        assert!(
            name.starts_with("chess_core::"),
            "public type `{name}` is not a chess_core type"
        );
    }

    // Values returned by the public API are project-owned too.
    let game = GameState::new();
    let values: Vec<String> = vec![
        type_name_of_val(&game.board().clone()).to_string(),
        type_name_of_val(&game.side_to_move()).to_string(),
        type_name_of_val(&game.legal_moves()[0]).to_string(),
        type_name_of_val(&game.castling_rights()).to_string(),
        type_name_of_val(&game.status()).to_string(),
        type_name_of_val(&game.piece_at(ChessSquare::new(4, 0).unwrap())).to_string(),
    ];
    for name in values {
        assert!(
            !name.contains("cozy"),
            "API returned engine-typed value: {name}"
        );
    }
}

#[test]
fn full_public_workflow_without_naming_engine_types() {
    let mut game = GameState::new();
    assert_eq!(game.side_to_move(), ChessColor::White);
    assert_eq!(game.halfmove_clock(), 0);
    assert_eq!(game.fullmove_number(), 1);

    // Concrete piece lookup through the public API only.
    let e1 = ChessSquare::parse("e1").unwrap();
    assert_eq!(
        game.piece_at(e1),
        Some((ChessColor::White, ChessPiece::King))
    );
    let e8 = ChessSquare::parse("e8").unwrap();
    assert_eq!(
        game.piece_at(e8),
        Some((ChessColor::Black, ChessPiece::King))
    );

    // Play a full opening sequence via inherent UCI parsing/formatting.
    for uci in ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"] {
        let mv = ChessMove::parse_uci(uci).unwrap();
        assert_eq!(mv.to_uci_string(), uci);
        game.make_move(mv).unwrap();
    }
    assert_eq!(game.history().len(), 6);
    assert_eq!(game.side_to_move(), ChessColor::White);
    assert_eq!(game.status(), PositionStatus::Ongoing);
    assert!(!game.is_in_check(ChessColor::White));
    assert!(!game.is_in_check(ChessColor::Black));

    // Board-level workflow: checkmate detection with the correct winner.
    let mut board = ChessBoard::new();
    for uci in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        board = board.apply(ChessMove::parse_uci(uci).unwrap()).unwrap();
    }
    assert_eq!(
        board.position_status(),
        PositionStatus::Checkmate {
            winner: ChessColor::Black
        }
    );
    assert!(board.is_in_check(ChessColor::White));

    // Uncapped halfmove clock through the public API (amendment A).
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 150 80";
    let board = ChessBoard::from_fen(fen).unwrap();
    assert_eq!(board.halfmove_clock(), 150);
    assert_eq!(board.to_fen(), fen);

    // Public-API perft (start position, depth 3) using only
    // `legal_moves` + `apply`.
    fn public_perft(board: &ChessBoard, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        board
            .legal_moves()
            .iter()
            .map(|mv| public_perft(&board.apply(*mv).unwrap(), depth - 1))
            .sum()
    }
    assert_eq!(public_perft(&ChessBoard::new(), 3), 8_902);
}
