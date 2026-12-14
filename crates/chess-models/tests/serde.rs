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
fn every_command_round_trips_through_json() {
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
    for cmd in &cases {
        let json = serde_json::to_value(cmd).unwrap();
        let back: Command = serde_json::from_value(json).unwrap();
        assert_eq!(&back, cmd);
    }
    assert_eq!(cases.len(), 11, "§4.2 defines exactly eleven commands");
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
    let json = serde_json::to_value(&gid).unwrap();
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
fn invitation_token_serializes_transparently() {
    let token = InvitationToken::new("abc123");
    let json = serde_json::to_value(&token).unwrap();
    assert_eq!(json, json!("abc123"));
    let back: InvitationToken = serde_json::from_value(json).unwrap();
    assert_eq!(back, token);
    assert_eq!(back.as_str(), "abc123");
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
