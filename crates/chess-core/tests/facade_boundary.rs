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
    ChessBoard, ChessCastleRights, ChessColor, ChessError, ChessGame, ChessGameStatus, ChessMove,
    ChessPiece, ChessResult, ChessSquare, ClaimInadmissibleReason, ClaimedDraw,
    DrawClaimEvaluation, DrawClaimRule, DrawReason, GameHistory, PenaltyDue, PositionStatus,
    PromotionPiece, RepetitionKey,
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
        type_name::<ChessGameStatus>(),
        type_name::<DrawReason>(),
        type_name::<DrawClaimRule>(),
        type_name::<DrawClaimEvaluation>(),
        type_name::<ClaimInadmissibleReason>(),
        type_name::<ClaimedDraw>(),
        type_name::<PenaltyDue>(),
        type_name::<ChessCastleRights>(),
        type_name::<ChessError>(),
        type_name::<ChessGame>(),
        type_name::<RepetitionKey>(),
        type_name::<GameHistory>(),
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
    let game = ChessGame::new();
    let values: Vec<String> = vec![
        type_name_of_val(&game.current_position().clone()).to_string(),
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
    let mut game = ChessGame::new();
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
        game.apply_move(mv).unwrap();
    }
    assert_eq!(game.moves().len(), 6);
    assert_eq!(game.side_to_move(), ChessColor::White);
    assert_eq!(game.status(), ChessGameStatus::Ongoing);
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

/// M1 verification audit (task 4): every public constructor, method
/// return type, field type, and trait representation exercised here
/// must be project-owned. `type_name` is checked for values (not just
/// named types), the `Debug` output of board-holding types must not
/// describe engine internals, and `ChessError` must be usable as a
/// plain `std::error::Error` without engine types.
#[test]
fn every_public_constructor_return_and_trait_is_project_owned() {
    fn assert_project_owned(name: String, what: &str) {
        assert!(
            !name.contains("cozy"),
            "{what} leaks an engine type: {name}"
        );
    }

    // --- Constructors and their return types ---
    let board = ChessBoard::new();
    let board_default = ChessBoard::default();
    assert_eq!(board, board_default);
    let parsed: ChessResult<ChessBoard> = ChessBoard::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 150 40");
    assert_project_owned(
        type_name::<ChessResult<ChessBoard>>().into(),
        "ChessResult<ChessBoard>",
    );
    let board = parsed.unwrap();
    assert_project_owned(
        type_name_of_val(&board).into(),
        "ChessBoard::from_fen value",
    );

    let mut game = ChessGame::new();
    let _ = ChessGame::default();
    assert_project_owned(
        type_name_of_val(&game.current_position()).into(),
        "ChessGame::current_position",
    );
    assert_project_owned(
        type_name_of_val(&game.history()).into(),
        "ChessGame::history slice",
    );
    let game2: ChessResult<ChessGame> = ChessGame::from_fen(&board.to_fen());
    assert_project_owned(
        type_name::<ChessResult<ChessGame>>().into(),
        "ChessResult<ChessGame>",
    );
    let _ = game2.unwrap();

    // --- Methods returning owned/project types, by value ---
    let legal = board.legal_moves();
    assert_project_owned(type_name_of_val(&legal).into(), "legal_moves Vec");
    if let Some(first) = legal.first() {
        assert_project_owned(type_name_of_val(first).into(), "legal_moves element");
    }
    let applied: ChessResult<ChessBoard> =
        ChessBoard::new().apply(ChessMove::parse_uci("e2e4").unwrap());
    assert_project_owned(
        type_name::<ChessResult<ChessBoard>>().into(),
        "apply result",
    );
    assert!(applied.is_ok());
    assert_project_owned(
        type_name_of_val(&board.castling_rights_for(ChessColor::White)).into(),
        "castling_rights_for",
    );
    assert_project_owned(
        type_name_of_val(&board.en_passant()).into(),
        "en_passant Option",
    );
    assert_project_owned(
        type_name_of_val(&board.piece_at(sq_e2())).into(),
        "piece_at Option tuple",
    );
    assert_project_owned(
        type_name_of_val(&board.position_status().winner()).into(),
        "PositionStatus::winner Option",
    );
    assert_project_owned(
        type_name_of_val(&PromotionPiece::from_char('q')).into(),
        "PromotionPiece::from_char",
    );
    assert_project_owned(
        type_name_of_val(&ChessSquare::new(4, 0)).into(),
        "ChessSquare::new Option",
    );
    assert_project_owned(
        type_name_of_val(&game.apply_move(ChessMove::parse_uci("e2e4").unwrap())).into(),
        "ChessGame::apply_move result",
    );

    // --- M2: RepetitionKey / GameHistory surface ---
    let key = board.repetition_key();
    assert_project_owned(type_name_of_val(&key).into(), "ChessBoard::repetition_key");
    assert_project_owned(
        type_name_of_val(&RepetitionKey::from_board(&board)).into(),
        "RepetitionKey::from_board",
    );
    assert_project_owned(
        type_name_of_val(&key.side_to_move()).into(),
        "RepetitionKey::side_to_move",
    );
    assert_project_owned(
        type_name_of_val(&key.castling_rights()).into(),
        "RepetitionKey::castling_rights",
    );
    assert_project_owned(
        type_name_of_val(&key.effective_en_passant()).into(),
        "RepetitionKey::effective_en_passant",
    );
    assert_project_owned(
        type_name_of_val(&key.piece_at(sq_e2())).into(),
        "RepetitionKey::piece_at",
    );
    assert_project_owned(
        type_name_of_val(&key.placement()).into(),
        "RepetitionKey::placement",
    );
    let history_result: ChessResult<GameHistory> = GameHistory::from_fen(&board.to_fen());
    assert_project_owned(
        type_name::<ChessResult<GameHistory>>().into(),
        "ChessResult<GameHistory>",
    );
    let history = history_result.unwrap();
    assert_project_owned(
        type_name_of_val(&history).into(),
        "GameHistory::from_fen value",
    );
    assert_project_owned(
        type_name_of_val(history.initial_position()).into(),
        "GameHistory::initial_position",
    );
    assert_project_owned(
        type_name_of_val(history.current_position()).into(),
        "GameHistory::current_position",
    );
    assert_project_owned(
        type_name_of_val(history.positions()).into(),
        "GameHistory::positions slice",
    );
    assert_project_owned(
        type_name_of_val(history.moves()).into(),
        "GameHistory::moves slice",
    );
    assert_project_owned(
        type_name_of_val(history.repetition_keys()).into(),
        "GameHistory::repetition_keys slice",
    );
    assert_project_owned(
        type_name_of_val(&history.key_at(0)).into(),
        "GameHistory::key_at",
    );
    assert_project_owned(
        type_name_of_val(&history.current_key()).into(),
        "GameHistory::current_key",
    );
    assert_project_owned(
        type_name_of_val(&history.position_at(0)).into(),
        "GameHistory::position_at",
    );
    // A constructed history (standard start) for the mutating path.
    let mut start_history = GameHistory::new(ChessBoard::new());
    assert_project_owned(
        type_name_of_val(&start_history).into(),
        "GameHistory::new value",
    );
    assert_project_owned(
        type_name_of_val(&start_history.apply_move(ChessMove::parse_uci("e2e4").unwrap())).into(),
        "GameHistory::apply_move result",
    );
    assert_project_owned(
        type_name_of_val(&start_history.validate()).into(),
        "GameHistory::validate result",
    );
    assert_project_owned(
        type_name_of_val(&GameHistory::reconstruct(
            ChessBoard::new(),
            &[ChessMove::parse_uci("e2e4").unwrap()],
        ))
        .into(),
        "GameHistory::reconstruct result",
    );

    // --- M3: termination / draw-claim surface ---
    let mut claim_history =
        GameHistory::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 51")
            .unwrap();
    assert_project_owned(
        type_name_of_val(&claim_history.game_status()).into(),
        "GameHistory::game_status",
    );
    assert_project_owned(
        type_name_of_val(&claim_history.claimable_draws()).into(),
        "GameHistory::claimable_draws Vec",
    );
    if let Some(rule) = claim_history.claimable_draws().first() {
        assert_project_owned(type_name_of_val(rule).into(), "claimable_draws element");
        assert_project_owned(
            type_name_of_val(&rule.reason()).into(),
            "DrawClaimRule::reason",
        );
    }
    assert_project_owned(
        type_name_of_val(&claim_history.evaluate_draw_claim(
            ChessColor::White,
            DrawClaimRule::FiftyMove,
            None,
        ))
        .into(),
        "GameHistory::evaluate_draw_claim",
    );
    assert_project_owned(
        type_name_of_val(&claim_history.claimed_draw()).into(),
        "GameHistory::claimed_draw before claim",
    );
    let claim_result =
        claim_history.apply_draw_claim(ChessColor::White, DrawClaimRule::FiftyMove, None);
    assert_project_owned(
        type_name_of_val(&claim_result).into(),
        "GameHistory::apply_draw_claim result",
    );
    let evaluation = claim_result.unwrap();
    assert_project_owned(
        type_name_of_val(&evaluation.penalty_due()).into(),
        "DrawClaimEvaluation::penalty_due",
    );
    assert_project_owned(
        type_name_of_val(&evaluation.intended_move()).into(),
        "DrawClaimEvaluation::intended_move",
    );
    let claimed = claim_history.claimed_draw().unwrap();
    assert_project_owned(type_name_of_val(&claimed).into(), "ClaimedDraw value");
    assert_project_owned(
        type_name_of_val(&claimed.reason()).into(),
        "ClaimedDraw::reason",
    );
    assert_project_owned(
        type_name_of_val(&claimed.claimer()).into(),
        "ClaimedDraw::claimer",
    );
    assert_project_owned(
        type_name_of_val(&claimed.intended_move()).into(),
        "ClaimedDraw::intended_move",
    );
    assert_project_owned(
        type_name_of_val(&PenaltyDue {
            beneficiary: ChessColor::Black,
        })
        .into(),
        "PenaltyDue value",
    );
    assert_project_owned(
        type_name_of_val(&ChessBoard::new().is_dead_position()).into(),
        "ChessBoard::is_dead_position",
    );
    // ChessGameStatus helpers return project-owned values.
    let terminal_status = claim_history.game_status();
    assert_eq!(
        terminal_status,
        ChessGameStatus::Draw {
            reason: DrawReason::FiftyMoveClaim
        }
    );
    assert_project_owned(
        type_name_of_val(&terminal_status.draw_reason()).into(),
        "ChessGameStatus::draw_reason",
    );
    assert_project_owned(
        type_name_of_val(&terminal_status.winner()).into(),
        "ChessGameStatus::winner",
    );
    // A history carrying a latched claim must not leak engine types
    // through Debug either.
    let claimed_rendered = format!("{claim_history:?}");
    for needle in ["cozy", "BitBoard", "Zobrist", "inner:"] {
        assert!(
            !claimed_rendered.contains(needle),
            "claimed GameHistory Debug leaks `{needle}`: {claimed_rendered}"
        );
    }

    // --- M4: SAN surface ---
    let san_board = ChessBoard::new();
    let san_mv = ChessMove::parse_uci("e2e4").unwrap();
    let san_result: ChessResult<String> = san_board.to_san(san_mv);
    assert_project_owned(
        type_name::<ChessResult<String>>().into(),
        "ChessBoard::to_san result",
    );
    let san_text = san_result.unwrap();
    assert_eq!(san_text, "e4");
    assert_project_owned(
        type_name_of_val(&san_text).into(),
        "ChessBoard::to_san String value",
    );
    assert_project_owned(
        type_name_of_val(&san_board.parse_san("e4")).into(),
        "ChessBoard::parse_san result",
    );
    assert_project_owned(
        type_name_of_val(&san_mv.to_uci_string()).into(),
        "ChessMove::to_uci_string String value",
    );
    let mut san_history = GameHistory::new(ChessBoard::new());
    assert_project_owned(
        type_name_of_val(&san_history.apply_move(san_mv)).into(),
        "GameHistory::apply_move result (SAN section)",
    );
    assert_project_owned(
        type_name_of_val(&san_history.san_at(0)).into(),
        "GameHistory::san_at Option<String>",
    );
    assert_project_owned(
        type_name_of_val(&san_history.san_moves()).into(),
        "GameHistory::san_moves Vec<String>",
    );
    assert_eq!(san_history.san_moves(), ["e4"]);

    // --- Public fields are project types ---
    let mv = ChessMove::new(sq_e2(), ChessSquare::parse("e4").unwrap(), None);
    assert_project_owned(type_name_of_val(&mv.from).into(), "ChessMove.from");
    assert_project_owned(type_name_of_val(&mv.to).into(), "ChessMove.to");
    assert_project_owned(
        type_name_of_val(&mv.promotion).into(),
        "ChessMove.promotion",
    );
    let rights = ChessCastleRights::default();
    assert_eq!(
        rights,
        ChessCastleRights {
            white_kingside: false,
            white_queenside: false,
            black_kingside: false,
            black_queenside: false,
        }
    );
    assert_project_owned(
        type_name_of_val(&rights.white_kingside).into(),
        "ChessCastleRights field",
    );

    // --- Traits: Debug must not describe engine internals ---
    for (what, rendered) in [
        ("ChessBoard Debug", format!("{:?}", ChessBoard::new())),
        ("ChessGame Debug", format!("{:?}", ChessGame::new())),
    ] {
        // The project-owned `ChessCastleRights` type legitimately
        // appears in derived Debug output of keys and history.
        for needle in ["cozy", "BitBoard", "Zobrist", "inner:"] {
            assert!(
                !rendered.contains(needle),
                "{what} leaks `{needle}`: {rendered}"
            );
        }
    }
    // RepetitionKey/GameHistory Debug: the project-owned
    // `ChessCastleRights` legitimately appears in a key's Debug, so
    // the needle is the engine's bare `CastleRights` rendering via
    // `cozy`/`BitBoard`/`Zobrist`/`inner:` identifiers instead.
    for (what, rendered) in [
        (
            "RepetitionKey Debug",
            format!("{:?}", ChessBoard::new().repetition_key()),
        ),
        (
            "GameHistory Debug",
            format!("{:?}", GameHistory::new(ChessBoard::new())),
        ),
    ] {
        for needle in ["cozy", "BitBoard", "Zobrist", "inner:"] {
            assert!(
                !rendered.contains(needle),
                "{what} leaks `{needle}`: {rendered}"
            );
        }
    }
    // Display/Debug of project types render only project content.
    assert_eq!(ChessSquare::parse("e2").unwrap().to_string(), "e2");
    assert_eq!(
        ChessError::GameAlreadyOver.to_string(),
        "Game is already over"
    );
    // ChessError is a std error (object-safe) with no engine payload.
    fn assert_std_error<E: std::error::Error>(_: &E) {}
    assert_std_error(&ChessError::GameAlreadyOver);
    assert_std_error(&ChessError::IllegalMove(mv));
    assert_std_error(&ChessError::IllegalMoveAtPly { ply: 2, mv });
    assert_std_error(&ChessError::HistoryMismatch {
        ply: 1,
        reason: "test".to_string(),
    });
}

fn sq_e2() -> ChessSquare {
    ChessSquare::parse("e2").unwrap()
}
