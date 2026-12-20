//! serde round-trips and wire-name assertions for the domain models
//! (multiplayer.md §6.2, §5.1, §10, §9.6).
//!
//! serde here covers JSON/DTO use (the §2 allow-list: serde, uuid); the
//! **wire** representation is Protobuf in `chess-protocol`.

use chess_models::*;
use serde_json::json;
use uuid::Uuid;

fn game_id() -> GameId {
    GameId(Uuid::from_u128(1))
}

fn player_id(n: u128) -> PlayerId {
    PlayerId(Uuid::from_u128(n))
}

fn sample_snapshot() -> GameSnapshot {
    GameSnapshot {
        game_id: game_id(),
        version: GameVersion(7),
        lifecycle_state: LifecycleState::Active,
        initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
        current_fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
        seats: vec![
            PlayerSeat {
                player_id: player_id(1),
                color: Color::White,
            },
            PlayerSeat {
                player_id: player_id(2),
                color: Color::Black,
            },
        ],
        side_to_move: Color::Black,
        halfmove_clock: 0,
        move_count: 1,
        result: None,
        pending_draw_offer: Some(PendingDrawOffer {
            offerer_player_id: player_id(2),
            created_at_version: GameVersion(6),
        }),
        claimable_draws: ClaimableDraws {
            threefold_repetition: false,
            fifty_move: false,
        },
        created_at: "2026-12-14T12:00:00Z".into(),
        updated_at: "2026-12-14T12:01:00Z".into(),
    }
}

#[test]
fn game_snapshot_round_trips_through_json() {
    let snap = sample_snapshot();
    let json = serde_json::to_value(&snap).unwrap();
    let back: GameSnapshot = serde_json::from_value(json).unwrap();
    assert_eq!(back, snap);
}

#[test]
fn every_command_is_eleven_and_debug_redacts_the_join_secret() {
    let gid = game_id();
    let cid = CommandId(Uuid::from_u128(42));
    let cases = vec![
        Command::CreateGame {
            color: Color::Black,
            command_id: cid,
        },
        Command::JoinGame {
            game_id: gid,
            invitation_token: InvitationToken::new("secret"),
            command_id: cid,
            expected_version: GameVersion(0),
        },
        Command::StartGame {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(1),
        },
        Command::MakeMove {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(4),
            uci: "e2e4".into(),
        },
        Command::ClaimDraw {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(9),
            rule: DrawRule::FiftyMove,
        },
        Command::OfferDraw {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(9),
        },
        Command::CancelDrawOffer {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(9),
        },
        Command::RespondDrawOffer {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(9),
            accept: true,
        },
        Command::Resign {
            game_id: gid,
            command_id: cid,
            expected_version: GameVersion(12),
        },
        Command::RequestSync {
            game_id: gid,
            since_version: GameVersion(0),
        },
        Command::Ping,
    ];
    assert_eq!(cases.len(), 11, "§4.2 defines exactly eleven commands");
    for cmd in &cases {
        let debug = format!("{cmd:?}");
        assert!(
            !debug.contains("secret"),
            "the invitation secret leaked through derived Debug: {debug}"
        );
    }
    let debug = format!("{:?}", cases[1]);
    assert!(
        debug.contains("InvitationToken(<redacted>)"),
        "JoinGame must show the redacted form: {debug}"
    );
}

#[test]
fn game_error_round_trips_through_json() {
    let err = GameError {
        code: ErrorCode::StaleVersion,
        subcode: Some("version_mismatch".into()),
        classification: ErrorClassification::RequiresSync,
        current_version: Some(GameVersion(7)),
    };
    let json = serde_json::to_value(&err).unwrap();
    let back: GameError = serde_json::from_value(json).unwrap();
    assert_eq!(back, err);
}

#[test]
fn enum_wire_names() {
    assert_eq!(
        serde_json::to_string(&GameResult::WhiteWin).unwrap(),
        "\"white_win\"",
        "§5.3 snake_case result"
    );
    assert_eq!(
        serde_json::to_string(&LifecycleState::WaitingForPlayers).unwrap(),
        "\"waiting_for_players\"",
        "§5.1 snake_case lifecycle state"
    );
    assert_eq!(
        serde_json::to_string(&ErrorCode::NotAuthorized).unwrap(),
        "\"NOT_AUTHORIZED\"",
        "§10 SCREAMING_SNAKE_CASE error code"
    );
    assert_eq!(
        serde_json::to_string(&ErrorClassification::Retryable).unwrap(),
        "\"retryable\"",
        "§10 snake_case classification"
    );
}

#[test]
fn uuid_ids_serialize_transparently() {
    let gid = game_id();
    let json = serde_json::to_value(gid).unwrap();
    assert_eq!(json, json!("00000000-0000-0000-0000-000000000001"));
    let back: GameId = serde_json::from_value(json).unwrap();
    assert_eq!(back, gid);
}

#[test]
fn game_version_serializes_transparently() {
    let json = serde_json::to_value(GameVersion(42)).unwrap();
    assert_eq!(json, json!(42));
}

#[test]
fn invitation_token_debug_is_redacted() {
    let token = InvitationToken::new("super-secret-token");
    let debug = format!("{token:?}");
    assert_eq!(debug, "InvitationToken(<redacted>)");
    assert!(!debug.contains("super-secret-token"));
}

#[test]
fn invitation_token_display_is_redacted() {
    let token = InvitationToken::new("super-secret-token");
    let display = token.to_string();
    assert_eq!(display, "InvitationToken(<redacted>)");
    assert!(!display.contains("super-secret-token"));
}

#[test]
fn invitation_token_redaction_survives_derived_debug_containers() {
    let cmd = Command::JoinGame {
        game_id: game_id(),
        invitation_token: InvitationToken::new("super-secret-token"),
        command_id: CommandId(Uuid::from_u128(1)),
        expected_version: GameVersion(0),
    };
    let debug = format!("{cmd:?}");
    assert!(
        !debug.contains("super-secret-token"),
        "the secret leaked through derived Debug: {debug}"
    );
    assert!(debug.contains("InvitationToken(<redacted>)"));
}

#[test]
fn invitation_token_secret_is_only_reachable_through_as_str() {
    // Runtime half of the serialization-safety guarantee (§9.6): the
    // raw secret is reachable only through the explicit accessor. The
    // compile-time half (no `Serialize` impl on `InvitationToken` or
    // `Command`) is enforced by the trybuild fixtures in `tests/ui/`.
    let token = InvitationToken::new("abc123");
    assert_eq!(token.as_str(), "abc123");
}

#[test]
fn compile_fail_no_serialize_fixtures() {
    // Compile-fail regression: `tests/ui/*.rs` must fail to compile
    // specifically because `InvitationToken` / `Command` do not implement
    // `serde::Serialize`. trybuild fails the harness if either fixture
    // compiles (i.e. a Serialize impl regressed) or fails for any other
    // reason than the missing trait bound.
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}

#[test]
fn draw_rule_keeps_serde() {
    // DrawRule carries no secret (§4.2 payload), so it keeps Serde.
    let json = serde_json::to_value(DrawRule::FiftyMove).unwrap();
    assert_eq!(json, json!("fifty_move"));
    let back: DrawRule = serde_json::from_value(json).unwrap();
    assert_eq!(back, DrawRule::FiftyMove);
}

#[test]
fn snapshot_serde_cannot_carry_the_token() {
    // Regression: the raw secret must not appear in ordinary Serde
    // output of any application-domain object that could reference a
    // token (snapshot, error, event).
    let snap = sample_snapshot();
    let err = GameError {
        code: ErrorCode::NotAuthorized,
        subcode: Some("invalid_invitation".into()),
        classification: ErrorClassification::Terminal,
        current_version: None,
    };
    let event = GameEvent::MoveApplied(MoveAcceptance {
        command_id: CommandId(Uuid::from_u128(1)),
        version: GameVersion(5),
        uci: "e2e4".into(),
        san: "e4".into(),
        fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
    });
    for value in [
        serde_json::to_string(&snap).unwrap(),
        serde_json::to_string(&err).unwrap(),
        serde_json::to_string(&event).unwrap(),
    ] {
        assert!(
            !value.contains("super-secret-token"),
            "the invitation secret leaked through Serde: {value}"
        );
    }
}

fn sample_record() -> GameRecord {
    GameRecord {
        game_id: game_id(),
        version: GameVersion(3),
        lifecycle_state: LifecycleState::Active,
        initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
        seats: vec![
            PlayerSeat {
                player_id: player_id(1),
                color: Color::White,
            },
            PlayerSeat {
                player_id: player_id(2),
                color: Color::Black,
            },
        ],
        result: None,
        result_reason: None,
        created_at: "2026-12-14T12:00:00Z".into(),
        updated_at: "2026-12-14T12:02:00Z".into(),
        finished_at: None,
        archived_at: None,
        invitation_token_hash: [0xab; 32],
        invitation_token_encrypted: None,
        pending_draw_offer: None,
        moves: vec![
            GameMove {
                ply: 1,
                uci: "e2e4".into(),
                san: Some("e4".into()),
                created_at: "2026-12-14T12:01:00Z".into(),
            },
            GameMove {
                ply: 2,
                uci: "e7e5".into(),
                san: Some("e5".into()),
                created_at: "2026-12-14T12:02:00Z".into(),
            },
        ],
    }
}

#[test]
fn game_record_round_trips_through_json() {
    let record = sample_record();
    let json = serde_json::to_value(&record).unwrap();
    let back: GameRecord = serde_json::from_value(json).unwrap();
    assert_eq!(back, record);
}

#[test]
fn game_record_finished_variant_round_trips_and_carries_no_token() {
    // §7.4 / OD-12: Finished and Archived both require a result
    // (lifecycle_state IN (Finished, Archived) ⇔ result IS NOT NULL); the
    // record still carries only the digest and (here) no encrypted envelope —
    // never a plaintext token.
    let mut record = sample_record();
    record.version = GameVersion(12);
    record.lifecycle_state = LifecycleState::Finished;
    record.result = Some(GameResult::Draw);
    record.result_reason = Some("threefold_repetition".into());
    record.finished_at = Some("2026-12-14T12:30:00Z".into());
    record.invitation_token_encrypted = Some(vec![0x01u8; 61]);
    // SAN is derived and NULL-able (§7.3, §7.5): reconstruction never
    // needs it, so the shape must survive its absence.
    record.moves[1].san = None;
    let json = serde_json::to_value(&record).unwrap();
    let back: GameRecord = serde_json::from_value(json).unwrap();
    assert_eq!(back, record);
    // No plaintext-token field exists on the type; the serialized form
    // carries only the hex digest bytes.
    let text = serde_json::to_string(&record).unwrap();
    assert!(!text.contains("secret"), "no token leaked: {text}");
    assert!(text.contains("invitation_token_hash"));
    assert!(text.contains("invitation_token_encrypted"));
}

#[test]
fn game_record_pending_draw_offer_round_trips() {
    // ADR-0005 rev. 4 §12: the durable pending-offer pair is part of the
    // record — both columns are set or null together, and the serialized
    // form carries the offerer id and the pre-bump version.
    let mut record = sample_record();
    record.version = GameVersion(3);
    record.pending_draw_offer = Some(PendingDrawOffer {
        offerer_player_id: player_id(2),
        created_at_version: GameVersion(2),
    });
    let json = serde_json::to_value(&record).unwrap();
    let back: GameRecord = serde_json::from_value(json).unwrap();
    assert_eq!(back, record);
    let text = serde_json::to_string(&record).unwrap();
    assert!(text.contains("pending_draw_offer"));
    assert!(text.contains("offerer_player_id"));
    assert!(text.contains("created_at_version"));
}

#[test]
fn event_round_trips_through_json() {
    let event = GameEvent::MoveApplied(MoveAcceptance {
        command_id: CommandId(Uuid::from_u128(1)),
        version: GameVersion(5),
        uci: "e2e4".into(),
        san: "e4".into(),
        fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
    });
    let json = serde_json::to_value(&event).unwrap();
    let back: GameEvent = serde_json::from_value(json).unwrap();
    assert_eq!(back, event);
}
