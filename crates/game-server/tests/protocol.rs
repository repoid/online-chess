//! Wire-protocol tests (P3-M2): D-2 ack/event shapes, D-4 version
//! validation, envelope identity, and token-leak boundaries — driven through
//! the registry's `handle_frame` / `upgrade` seam and the `conv` layer.
//!
//! Generated Protobuf messages deliberately have no `Debug`, so every
//! assertion here matches explicitly and panics with static strings.

mod common;

use chess_core::{ChessGame, ChessMove};
use chess_models::{
    Color, DrawRule, ErrorCode, GameEvent, GameEventEnvelope, GameResult, GameVersion,
    InvitationToken, LifecycleState, MoveAcceptance,
};
use chess_protocol::{v1 as proto, PROTOCOL_MAJOR, PROTOCOL_MINOR};
use common::*;
use game_server::conv;
use game_server::security::{AuthFailureReason, AuthMethod, Credential};
use game_server::session::{ConnectionSession, FrameInput, FrameOutcome};
use game_server::version::{check, VersionDecision};
use game_server::{CommandAck, GameRegistry};
use prost::Message as _;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn current_version() -> proto::Version {
    proto::Version {
        major: PROTOCOL_MAJOR,
        minor: PROTOCOL_MINOR,
    }
}

fn id(seed: u128) -> String {
    uuid::Uuid::from_u128(seed).to_string()
}

fn versioned(
    version: Option<(u32, u32)>,
    request_id: &str,
    command: proto::client_message::Command,
) -> FrameInput {
    FrameInput::Decodable(proto::ClientMessage {
        protocol_version: version.map(|(major, minor)| proto::Version { major, minor }),
        request_id: request_id.to_string(),
        command: Some(command),
    })
}

fn frame(request_id: &str, command: proto::client_message::Command) -> FrameInput {
    versioned(Some((PROTOCOL_MAJOR, PROTOCOL_MINOR)), request_id, command)
}

fn wire_ping() -> proto::client_message::Command {
    proto::client_message::Command::Ping(proto::Ping {})
}

fn wire_create(seed: u128, color: proto::Color) -> proto::client_message::Command {
    proto::client_message::Command::CreateGame(proto::CreateGame {
        command_id: id(seed),
        color: color as i32,
    })
}

fn wire_join(
    game_uuid: &str,
    token: &str,
    seed: u128,
    expected: u64,
) -> proto::client_message::Command {
    proto::client_message::Command::JoinGame(proto::JoinGame {
        game_id: game_uuid.to_string(),
        invitation_token: token.to_string(),
        command_id: id(seed),
        expected_version: expected,
    })
}

fn wire_start(game_uuid: &str, seed: u128, expected: u64) -> proto::client_message::Command {
    proto::client_message::Command::StartGame(proto::StartGame {
        game_id: game_uuid.to_string(),
        command_id: id(seed),
        expected_version: expected,
    })
}

fn wire_move(
    game_uuid: &str,
    seed: u128,
    expected: u64,
    uci: &str,
) -> proto::client_message::Command {
    proto::client_message::Command::MakeMove(proto::MakeMove {
        game_id: game_uuid.to_string(),
        command_id: id(seed),
        expected_version: expected,
        uci: uci.to_string(),
    })
}

fn wire_claim(
    game_uuid: &str,
    seed: u128,
    expected: u64,
    rule: proto::DrawRule,
) -> proto::client_message::Command {
    proto::client_message::Command::ClaimDraw(proto::ClaimDraw {
        game_id: game_uuid.to_string(),
        command_id: id(seed),
        expected_version: expected,
        rule: rule as i32,
    })
}

fn wire_sync(game_uuid: &str) -> proto::client_message::Command {
    proto::client_message::Command::RequestSync(proto::RequestSync {
        game_id: game_uuid.to_string(),
        since_version: 0,
    })
}

/// Assert the session holds exactly one queued message and return it.
fn only_message(session: &mut ConnectionSession) -> proto::ServerMessage {
    let queued = session.drain();
    assert_eq!(queued.len(), 1, "exactly one message expected per frame");
    queued.into_iter().next().expect("single queued message")
}

fn as_ack(message: &proto::ServerMessage) -> &proto::CommandAck {
    match &message.message {
        Some(proto::server_message::Message::CommandAck(ack)) => ack,
        _ => panic!("expected a CommandAck message"),
    }
}

fn as_error(message: &proto::ServerMessage) -> &proto::Error {
    match &message.message {
        Some(proto::server_message::Message::Error(error)) => error,
        _ => panic!("expected an Error message"),
    }
}

fn as_snapshot(message: &proto::ServerMessage) -> &proto::Snapshot {
    match &message.message {
        Some(proto::server_message::Message::Snapshot(snapshot)) => snapshot,
        _ => panic!("expected a Snapshot message"),
    }
}

fn ack_game_created(message: &proto::ServerMessage) -> &proto::GameCreated {
    match &as_ack(message).ack {
        Some(proto::command_ack::Ack::GameCreated(created)) => created,
        _ => panic!("expected a GameCreated ack"),
    }
}

fn ack_command_accepted(message: &proto::ServerMessage) -> &proto::CommandAccepted {
    match &as_ack(message).ack {
        Some(proto::command_ack::Ack::CommandAccepted(accepted)) => accepted,
        _ => panic!("expected a CommandAccepted ack"),
    }
}

fn ack_draw_claim_result(message: &proto::ServerMessage) -> &proto::DrawClaimResult {
    match &as_ack(message).ack {
        Some(proto::command_ack::Ack::DrawClaimResult(result)) => result,
        _ => panic!("expected a DrawClaimResult ack"),
    }
}

/// Send one `MakeMove` frame and return its `MoveAccepted` payload.
fn send_move(
    registry: &GameRegistry,
    session: &mut ConnectionSession,
    request_id: &str,
    game_uuid: &str,
    seed: u128,
    expected: u64,
    uci: &str,
) -> proto::MoveAccepted {
    let outcome = registry.handle_frame(
        session,
        frame(request_id, wire_move(game_uuid, seed, expected, uci)),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(session);
    match &message.message {
        Some(proto::server_message::Message::CommandAck(ack)) => match &ack.ack {
            Some(proto::command_ack::Ack::MoveAccepted(accepted)) => accepted.clone(),
            _ => panic!("expected a MoveAccepted ack"),
        },
        _ => panic!("expected a CommandAck message"),
    }
}

/// Byte-wise substring search (the token is raw Base64 ASCII; lossy UTF-8
/// conversion could in principle hide a match).
fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    needle.len() <= haystack.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

// ---------------------------------------------------------------------------
// D-4: protocol constants and version validation
// ---------------------------------------------------------------------------

#[test]
fn protocol_constants_and_version_check() {
    // D-4: the P3-M1 baseline was 1.0; D-1/D-2 wire additions make this 1.1.
    assert_eq!(PROTOCOL_MAJOR, 1);
    assert_eq!(PROTOCOL_MINOR, 1);

    let exact = current_version();
    assert_eq!(check(Some(&exact)), VersionDecision::Accept);

    let newer_minor = proto::Version {
        major: PROTOCOL_MAJOR,
        minor: PROTOCOL_MINOR + 1,
    };
    assert_eq!(check(Some(&newer_minor)), VersionDecision::AcceptMinorSkew);

    let older_minor = proto::Version {
        major: PROTOCOL_MAJOR,
        minor: 0,
    };
    assert_eq!(check(Some(&older_minor)), VersionDecision::AcceptMinorSkew);

    let other_major = proto::Version {
        major: PROTOCOL_MAJOR + 1,
        minor: 0,
    };
    assert_eq!(
        check(Some(&other_major)),
        VersionDecision::RejectMajorMismatch
    );

    // A missing version is treated as major 0 (§4.4).
    assert_eq!(check(None), VersionDecision::RejectMajorMismatch);
}

#[test]
fn ping_round_trip_and_minor_skew() {
    let h = Harness::new();
    let mut session = upgrade(
        &h,
        "conn-1",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("upgrade");

    let outcome = h
        .registry
        .handle_frame(&mut session, frame("req-1", wire_ping()));
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut session);
    assert_eq!(message.protocol_version, Some(current_version()));
    assert_eq!(message.request_id, "req-1");
    assert!(matches!(
        message.message,
        Some(proto::server_message::Message::Pong(_))
    ));

    // Same major with a different minor: accepted informationally, no
    // negotiation round-trip — the Pong still answers the frame.
    let skew = versioned(
        Some((PROTOCOL_MAJOR, PROTOCOL_MINOR + 1)),
        "req-2",
        wire_ping(),
    );
    let outcome = h.registry.handle_frame(&mut session, skew);
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut session);
    assert_eq!(message.request_id, "req-2");
    assert!(matches!(
        message.message,
        Some(proto::server_message::Message::Pong(_))
    ));

    assert_eq!(h.publisher.count(), 0, "Pong publishes nothing");
}

#[test]
fn major_mismatch_is_rejected_before_any_command_runs() {
    let h = Harness::new();
    let mut session = upgrade(
        &h,
        "conn-1",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("upgrade");

    // A CreateGame frame carrying a foreign major must never reach the
    // command pipeline: the version check runs first.
    let mismatch = versioned(
        Some((PROTOCOL_MAJOR + 1, 0)),
        "req-1",
        wire_create(100, proto::Color::White),
    );
    let outcome = h.registry.handle_frame(&mut session, mismatch);
    let error = match outcome {
        FrameOutcome::Close(Some(error)) => error,
        _ => panic!("expected Close(Some(error)) for a major mismatch"),
    };
    assert_eq!(error.code, ErrorCode::ProtocolVersionUnsupported);
    assert_eq!(error.subcode.as_deref(), Some("major_mismatch"));

    let message = only_message(&mut session);
    let wire_error = as_error(&message);
    assert_eq!(
        wire_error.code,
        proto::ErrorCode::ProtocolVersionUnsupported as i32
    );
    assert_eq!(wire_error.subcode, "major_mismatch");
    assert_eq!(
        wire_error.classification,
        proto::ErrorClassification::Terminal as i32
    );
    assert_eq!(wire_error.current_version, None);
    assert_eq!(message.request_id, "req-1");
    assert_eq!(message.protocol_version, Some(current_version()));
    assert_eq!(h.publisher.count(), 0);

    // A frame with no protocol_version at all is major 0: same rejection.
    let absent = versioned(None, "req-2", wire_ping());
    let outcome = h.registry.handle_frame(&mut session, absent);
    assert!(matches!(outcome, FrameOutcome::Close(Some(_))));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::ProtocolVersionUnsupported as i32
    );
}

#[test]
fn undecodable_frame_closes_silently() {
    let h = Harness::new();
    let mut session = upgrade(
        &h,
        "conn-1",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("upgrade");

    // §4.4: an undecodable first frame closes the connection with no Error.
    let outcome = h
        .registry
        .handle_frame(&mut session, FrameInput::Undecodable);
    assert!(matches!(outcome, FrameOutcome::Close(None)));
    assert!(!session.has_pending(), "no message may be queued");
    assert_eq!(h.publisher.count(), 0);
}

#[test]
fn malformed_frames_are_rejected_without_touching_state() {
    let h = Harness::new();
    let mut session = upgrade(
        &h,
        "conn-1",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("upgrade");

    // No command at all inside an otherwise valid frame.
    let missing = FrameInput::Decodable(proto::ClientMessage {
        protocol_version: Some(current_version()),
        request_id: "req-1".to_string(),
        command: None,
    });
    assert!(matches!(
        h.registry.handle_frame(&mut session, missing),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::InvalidCommand as i32
    );
    assert_eq!(as_error(&message).subcode, "missing_required_field");

    // A color outside the enum's valid range.
    let bad_color = frame(
        "req-2",
        proto::client_message::Command::CreateGame(proto::CreateGame {
            command_id: id(200),
            color: 7,
        }),
    );
    assert!(matches!(
        h.registry.handle_frame(&mut session, bad_color),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::InvalidCommand as i32
    );
    assert_eq!(as_error(&message).subcode, "bad_payload");

    // An unspecified draw rule.
    let bad_rule = frame(
        "req-3",
        wire_claim(&id(300), 301, 0, proto::DrawRule::Unspecified),
    );
    assert!(matches!(
        h.registry.handle_frame(&mut session, bad_rule),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::InvalidCommand as i32
    );
    assert_eq!(as_error(&message).subcode, "bad_payload");

    // A non-UUID game id.
    let bad_uuid = frame("req-4", wire_sync("not-a-uuid"));
    assert!(matches!(
        h.registry.handle_frame(&mut session, bad_uuid),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::InvalidCommand as i32
    );
    assert_eq!(as_error(&message).subcode, "bad_payload");

    // An empty game id.
    let empty_uuid = frame("req-5", wire_sync(""));
    assert!(matches!(
        h.registry.handle_frame(&mut session, empty_uuid),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::InvalidCommand as i32
    );
    assert_eq!(as_error(&message).subcode, "missing_required_field");

    assert_eq!(h.publisher.count(), 0);

    // The connection is still usable afterwards.
    assert!(matches!(
        h.registry
            .handle_frame(&mut session, frame("req-6", wire_ping())),
        FrameOutcome::Continued
    ));
    let message = only_message(&mut session);
    assert!(matches!(
        message.message,
        Some(proto::server_message::Message::Pong(_))
    ));
}

// ---------------------------------------------------------------------------
// Full wire round trip: create → join → start → moves → sync
// ---------------------------------------------------------------------------

#[test]
fn full_wire_round_trip_create_join_start_move_sync() {
    let h = Harness::new();
    let mut white = upgrade(
        &h,
        "conn-white",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("white upgrade");
    let mut black = upgrade(
        &h,
        "conn-black",
        Some(Credential::SessionCookie("player:2".to_string())),
    )
    .expect("black upgrade");

    // CreateGame over the wire: ack carries the game id, the single-use
    // token, the command id, and version 0 (§4.4, §9.6).
    let outcome = h.registry.handle_frame(
        &mut white,
        frame("c-1", wire_create(100, proto::Color::White)),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    let created = ack_game_created(&message);
    assert_eq!(created.command_id, id(100));
    assert_eq!(created.version, 0);
    assert!(!created.game_id.is_empty());
    assert!(!created.invitation_token.is_empty());
    let game_uuid = created.game_id.clone();
    let token = created.invitation_token.clone();
    assert_eq!(message.request_id, "c-1");

    // JoinGame with the token: generic CommandAccepted ack at version 1.
    let outcome = h.registry.handle_frame(
        &mut black,
        frame(
            "j-1",
            wire_join(&game_uuid, &token, 101, AFTER_JOIN_VERSION - 1),
        ),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut black);
    let joined = ack_command_accepted(&message);
    assert_eq!(joined.command_id, id(101));
    assert_eq!(joined.version, AFTER_JOIN_VERSION);

    // StartGame: CommandAccepted ack at version 2.
    let outcome = h.registry.handle_frame(
        &mut white,
        frame("s-1", wire_start(&game_uuid, 102, AFTER_JOIN_VERSION)),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    let started = ack_command_accepted(&message);
    assert_eq!(started.command_id, id(102));
    assert_eq!(started.version, AFTER_START_VERSION);

    // e2e4 by White: MoveAccepted ack at version 3, SAN/FEN cross-checked
    // against a chess-core replay (never hardcoded).
    let accepted = send_move(
        &h.registry,
        &mut white,
        "m-1",
        &game_uuid,
        103,
        AFTER_START_VERSION,
        "e2e4",
    );
    assert_eq!(accepted.command_id, id(103));
    assert_eq!(accepted.version, 3);
    assert_eq!(accepted.uci, "e2e4");
    let mut replay = ChessGame::new();
    replay
        .apply_move(ChessMove::parse_uci("e2e4").unwrap())
        .unwrap();
    assert_eq!(
        accepted.san,
        replay.history().san_at(replay.move_count() - 1).unwrap()
    );
    assert_eq!(accepted.fen, replay.to_fen());

    // A non-claimable draw claim is a processed command with a negative
    // evaluation: no transition, no version bump, no publication.
    let outcome = h.registry.handle_frame(
        &mut white,
        frame(
            "d-1",
            wire_claim(&game_uuid, 104, 3, proto::DrawRule::ThreefoldRepetition),
        ),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    let claim = ack_draw_claim_result(&message);
    assert!(!claim.granted);
    assert_eq!(claim.reason, "not_claimable");
    assert_eq!(claim.command_id, id(104));
    assert_eq!(claim.version, 3);
    assert_eq!(h.publisher.count(), 4, "the claim publishes nothing");

    // d7d5 by Black: MoveAccepted ack at version 4.
    let accepted = send_move(&h.registry, &mut black, "m-2", &game_uuid, 105, 3, "d7d5");
    assert_eq!(accepted.command_id, id(105));
    assert_eq!(accepted.version, 4);
    replay
        .apply_move(ChessMove::parse_uci("d7d5").unwrap())
        .unwrap();

    // RequestSync: the authoritative snapshot.
    let outcome = h
        .registry
        .handle_frame(&mut white, frame("y-1", wire_sync(&game_uuid)));
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    let snapshot = as_snapshot(&message);
    assert_eq!(snapshot.game_id, game_uuid);
    assert_eq!(snapshot.version, 4);
    assert_eq!(
        snapshot.lifecycle_state,
        proto::LifecycleState::Active as i32
    );
    assert_eq!(snapshot.seats.len(), 2);
    assert_eq!(snapshot.seats[0].player_id, id(1));
    assert_eq!(snapshot.seats[0].color, proto::Color::White as i32);
    assert_eq!(snapshot.seats[1].player_id, id(2));
    assert_eq!(snapshot.seats[1].color, proto::Color::Black as i32);
    assert_eq!(snapshot.side_to_move, proto::Color::White as i32);
    assert_eq!(snapshot.halfmove_clock, 0);
    assert_eq!(snapshot.move_count, 2);
    assert_eq!(snapshot.initial_fen, ChessGame::new().to_fen());
    assert_eq!(snapshot.current_fen, replay.to_fen());
    assert_eq!(snapshot.result, None);
    assert_eq!(snapshot.pending_draw_offer, None);
    let claimable = snapshot
        .claimable_draws
        .expect("Active game reports claimability");
    assert!(!claimable.threefold_repetition);
    assert!(!claimable.fifty_move);
    assert_eq!(snapshot.created_at, FIXED_TIME);
    assert_eq!(snapshot.updated_at, FIXED_TIME);

    // §4.4 publication order: one Event per committed transition, in order.
    assert_eq!(
        h.publisher.sequence(),
        vec![
            ("event", 0),
            ("event", 1),
            ("event", 2),
            ("event", 3),
            ("event", 4),
        ]
    );
    let events = h.publisher.events();
    assert_eq!(events.len(), 5);
    for envelope in &events {
        assert_eq!(envelope.game_id.0.to_string(), game_uuid);
    }
    match &events[0].event {
        GameEvent::GameCreated {
            creator_player_id,
            color,
        } => {
            assert_eq!(*creator_player_id, player(1));
            assert_eq!(*color, Color::White);
        }
        _ => panic!("expected GameCreated"),
    }
    match &events[1].event {
        GameEvent::GameJoined { player_id, color } => {
            assert_eq!(*player_id, player(2));
            assert_eq!(*color, Color::Black);
        }
        _ => panic!("expected GameJoined"),
    }
    assert!(matches!(events[2].event, GameEvent::GameStarted));
    match &events[3].event {
        GameEvent::MoveApplied(acceptance) => {
            assert_eq!(acceptance.uci, "e2e4");
            assert_eq!(acceptance.version.0, 3);
        }
        _ => panic!("expected MoveApplied"),
    }
    match &events[4].event {
        GameEvent::MoveApplied(acceptance) => {
            assert_eq!(acceptance.uci, "d7d5");
            assert_eq!(acceptance.version.0, 4);
        }
        _ => panic!("expected MoveApplied"),
    }
}

// ---------------------------------------------------------------------------
// §4.4 terminal delivery: ack plus post-transition snapshot
// ---------------------------------------------------------------------------

#[test]
fn terminal_move_delivers_ack_and_publishes_snapshot() {
    let h = Harness::new();
    let game = active_game(&h);
    let game_uuid = game.game_id.0.to_string();
    let mut white = upgrade(
        &h,
        "conn-white",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("white upgrade");
    let mut black = upgrade(
        &h,
        "conn-black",
        Some(Credential::SessionCookie("player:2".to_string())),
    )
    .expect("black upgrade");

    // Fool's mate over the wire: plies 1–3 are non-terminal, ply 4 mates.
    send_move(
        &h.registry,
        &mut white,
        "m-1",
        &game_uuid,
        200,
        2,
        FOOLS_MATE[0],
    );
    send_move(
        &h.registry,
        &mut black,
        "m-2",
        &game_uuid,
        201,
        3,
        FOOLS_MATE[1],
    );
    send_move(
        &h.registry,
        &mut white,
        "m-3",
        &game_uuid,
        202,
        4,
        FOOLS_MATE[2],
    );
    let accepted = send_move(
        &h.registry,
        &mut black,
        "m-4",
        &game_uuid,
        203,
        5,
        FOOLS_MATE[3],
    );
    assert_eq!(accepted.version, 6);
    assert!(accepted.san.ends_with('#'));

    // SAN cross-checked against a chess-core replay of the whole game.
    let mut replay = ChessGame::new();
    for uci in FOOLS_MATE {
        replay
            .apply_move(ChessMove::parse_uci(uci).unwrap())
            .unwrap();
    }
    assert_eq!(
        accepted.san,
        replay.history().san_at(replay.move_count() - 1).unwrap()
    );
    assert_eq!(accepted.fen, replay.to_fen());

    // §4.4: the terminal move publishes the post-transition snapshot.
    let snapshots = h.publisher.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].version.0, 6);
    assert_eq!(snapshots[0].lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshots[0].result, Some(GameResult::BlackWin));
    assert_eq!(h.publisher.sequence().last(), Some(&("snapshot", 6)));

    // Later moves are rejected by lifecycle, and the connection stays open.
    let outcome = h.registry.handle_frame(
        &mut white,
        frame("m-5", wire_move(&game_uuid, 204, 6, "h4h5")),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::GameNotActive as i32
    );
    assert_eq!(as_error(&message).subcode, "already_finished");
    assert_eq!(
        as_error(&message).classification,
        proto::ErrorClassification::Terminal as i32
    );
}

// ---------------------------------------------------------------------------
// §10 error wire shapes
// ---------------------------------------------------------------------------

#[test]
fn error_wire_shapes() {
    let h = Harness::new();
    let game = active_game(&h);
    let game_uuid = game.game_id.0.to_string();

    // Black moving first: NOT_YOUR_TURN / wrong_color / Terminal.
    let mut black = upgrade(
        &h,
        "conn-black",
        Some(Credential::SessionCookie("player:2".to_string())),
    )
    .expect("black upgrade");
    let outcome = h.registry.handle_frame(
        &mut black,
        frame(
            "e-1",
            wire_move(&game_uuid, 300, AFTER_START_VERSION, "e7e5"),
        ),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut black);
    assert_eq!(message.request_id, "e-1");
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::NotYourTurn as i32
    );
    assert_eq!(as_error(&message).subcode, "wrong_color");
    assert_eq!(
        as_error(&message).classification,
        proto::ErrorClassification::Terminal as i32
    );
    assert_eq!(as_error(&message).current_version, None);

    // A stale expected_version: STALE_VERSION carries current_version.
    let mut white = upgrade(
        &h,
        "conn-white",
        Some(Credential::SessionCookie("player:1".to_string())),
    )
    .expect("white upgrade");
    let outcome = h.registry.handle_frame(
        &mut white,
        frame("e-2", wire_move(&game_uuid, 301, 99, "e2e4")),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::StaleVersion as i32
    );
    assert_eq!(as_error(&message).subcode, "version_mismatch");
    assert_eq!(
        as_error(&message).classification,
        proto::ErrorClassification::RequiresSync as i32
    );
    assert_eq!(
        as_error(&message).current_version,
        Some(AFTER_START_VERSION)
    );

    // An unknown game: GAME_NOT_FOUND with an empty subcode.
    let outcome = h
        .registry
        .handle_frame(&mut white, frame("e-3", wire_sync(&id(777))));
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut white);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::GameNotFound as i32
    );
    assert_eq!(as_error(&message).subcode, "");

    // An upgraded but unseated connection: NOT_AUTHORIZED / not_seated.
    let mut eve = upgrade(
        &h,
        "conn-eve",
        Some(Credential::SessionCookie("player:3".to_string())),
    )
    .expect("eve upgrade");
    let outcome = h
        .registry
        .handle_frame(&mut eve, frame("e-4", wire_sync(&game_uuid)));
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut eve);
    assert_eq!(
        as_error(&message).code,
        proto::ErrorCode::NotAuthorized as i32
    );
    assert_eq!(as_error(&message).subcode, "not_seated");
}

// ---------------------------------------------------------------------------
// ConnectionReady shape (§9.2; transport fan-out is P3-M4)
// ---------------------------------------------------------------------------

#[test]
fn connection_ready_wire_shape() {
    let session = session_for(9);
    let message = conv::connection_ready(&session, fixed_time());
    assert_eq!(message.protocol_version, Some(current_version()));
    assert_eq!(message.request_id, "");
    match &message.message {
        Some(proto::server_message::Message::ConnectionReady(ready)) => {
            assert_eq!(ready.connection_id, "conn-9");
            assert_eq!(ready.player_id, id(9));
            assert_eq!(ready.server_time, FIXED_TIME);
        }
        _ => panic!("expected ConnectionReady"),
    }
    // The registry itself never queues ConnectionReady: delivery ordering
    // relative to acks is the transport's job (P3-M4).
    assert!(!session.has_pending());
}

// ---------------------------------------------------------------------------
// Upgrade-time identity (§9.1–§9.3, ADR-0009)
// ---------------------------------------------------------------------------

#[test]
fn upgrade_binds_the_principal_identity() {
    let h = Harness::new();

    let cookie = upgrade(
        &h,
        "c-1",
        Some(Credential::SessionCookie("player:7".to_string())),
    )
    .expect("cookie upgrade");
    assert_eq!(cookie.player_id(), player(7));
    assert_eq!(cookie.principal().auth_method, AuthMethod::Cookie);

    let ticket =
        upgrade(&h, "c-2", Some(Credential::Ticket("player:8".to_string()))).expect("ticket");
    assert_eq!(ticket.player_id(), player(8));
    assert_eq!(ticket.principal().auth_method, AuthMethod::Ticket);

    // No credential at all.
    match upgrade(&h, "c-3", None) {
        Err(error) => assert_eq!(error.reason, AuthFailureReason::MissingCredential),
        Ok(_) => panic!("expected MissingCredential"),
    }

    // An unrecognizable credential.
    match upgrade(
        &h,
        "c-4",
        Some(Credential::SessionCookie("garbage".to_string())),
    ) {
        Err(error) => assert_eq!(error.reason, AuthFailureReason::InvalidCredential),
        Ok(_) => panic!("expected InvalidCredential"),
    }

    // §9.6: an invitation token is never a transport credential.
    let created = create(&h, player(1), Color::White, 100);
    match upgrade(&h, "c-5", Some(Credential::Ticket(created.token.clone()))) {
        Err(error) => assert_eq!(error.reason, AuthFailureReason::InvalidCredential),
        Ok(_) => panic!("an invitation token must not authenticate"),
    }

    // The verified principal — never a client-supplied id — is the sole
    // identity source for commands on the connection.
    let mut session = upgrade(
        &h,
        "c-6",
        Some(Credential::SessionCookie("player:7".to_string())),
    )
    .expect("upgrade");
    // The token-recovery probe above already created one game; the wire
    // frame below adds exactly one more event.
    let events_before = h.publisher.count();
    let outcome = h.registry.handle_frame(
        &mut session,
        frame("g-1", wire_create(101, proto::Color::Black)),
    );
    assert!(matches!(outcome, FrameOutcome::Continued));
    let message = only_message(&mut session);
    let created_ack = ack_game_created(&message);
    assert_eq!(created_ack.version, 0);
    let events = h.publisher.events();
    assert_eq!(events.len(), events_before + 1);
    match &events[events_before].event {
        GameEvent::GameCreated {
            creator_player_id,
            color,
        } => {
            assert_eq!(*creator_player_id, player(7));
            assert_eq!(*color, Color::Black);
        }
        _ => panic!("expected GameCreated"),
    }
    assert_eq!(
        events[events_before].game_id.0.to_string(),
        created_ack.game_id
    );
    assert_eq!(events[events_before].version.0, 0);
}

// ---------------------------------------------------------------------------
// D-2: every event variant converts with envelope identity
// ---------------------------------------------------------------------------

#[test]
fn every_event_variant_converts_with_envelope_identity() {
    let gid = game_id(42);
    let mut replay = ChessGame::new();
    replay
        .apply_move(ChessMove::parse_uci("e2e4").unwrap())
        .unwrap();
    let san = replay
        .history()
        .san_at(replay.move_count() - 1)
        .unwrap()
        .to_string();

    let envelopes = vec![
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(3),
            event: GameEvent::MoveApplied(MoveAcceptance {
                command_id: command_id(1),
                version: GameVersion(3),
                uci: "e2e4".to_string(),
                san: san.clone(),
                fen: replay.to_fen(),
            }),
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(0),
            event: GameEvent::GameCreated {
                creator_player_id: player(1),
                color: Color::White,
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(1),
            event: GameEvent::GameJoined {
                player_id: player(2),
                color: Color::Black,
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(2),
            event: GameEvent::GameStarted,
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(1),
            event: GameEvent::GameCancelled {
                cancelled_by: player(1),
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(7),
            event: GameEvent::GameResigned {
                resigned_by: player(2),
                result: GameResult::WhiteWin,
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(4),
            event: GameEvent::DrawOffered {
                offerer_player_id: player(1),
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(5),
            event: GameEvent::DrawOfferCancelled {
                offerer_player_id: player(1),
            },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(6),
            event: GameEvent::DrawOfferResponded { accepted: true },
        },
        GameEventEnvelope {
            game_id: gid,
            version: GameVersion(8),
            event: GameEvent::DrawClaimGranted {
                rule: DrawRule::ThreefoldRepetition,
            },
        },
    ];

    // §4.4: game_id and version live only in the outer envelope.
    for envelope in &envelopes {
        let wire = conv::event_to_proto(envelope);
        assert_eq!(wire.version, envelope.version.0);
        assert_eq!(wire.game_id, gid.0.to_string());
    }

    // Explicit per-variant payload assertions (DrawOffered and
    // DrawOfferCancelled share a field, so variants are matched directly).
    match &conv::event_to_proto(&envelopes[0]).event {
        Some(proto::game_event::Event::MoveApplied(accepted)) => {
            assert_eq!(accepted.command_id, id(1));
            assert_eq!(accepted.uci, "e2e4");
            assert_eq!(accepted.san, san);
            assert_eq!(accepted.fen, replay.to_fen());
        }
        _ => panic!("expected MoveApplied"),
    }
    match &conv::event_to_proto(&envelopes[1]).event {
        Some(proto::game_event::Event::GameCreated(created)) => {
            assert_eq!(created.creator_player_id, id(1));
            assert_eq!(created.color, proto::Color::White as i32);
        }
        _ => panic!("expected GameCreated"),
    }
    match &conv::event_to_proto(&envelopes[2]).event {
        Some(proto::game_event::Event::GameJoined(joined)) => {
            assert_eq!(joined.player_id, id(2));
            assert_eq!(joined.color, proto::Color::Black as i32);
        }
        _ => panic!("expected GameJoined"),
    }
    assert!(matches!(
        conv::event_to_proto(&envelopes[3]).event,
        Some(proto::game_event::Event::GameStarted(_))
    ));
    match &conv::event_to_proto(&envelopes[4]).event {
        Some(proto::game_event::Event::GameCancelled(cancelled)) => {
            assert_eq!(cancelled.cancelled_by, id(1));
        }
        _ => panic!("expected GameCancelled"),
    }
    match &conv::event_to_proto(&envelopes[5]).event {
        Some(proto::game_event::Event::GameResigned(resigned)) => {
            assert_eq!(resigned.resigned_by, id(2));
            assert_eq!(resigned.result, proto::GameResult::WhiteWin as i32);
        }
        _ => panic!("expected GameResigned"),
    }
    match &conv::event_to_proto(&envelopes[6]).event {
        Some(proto::game_event::Event::DrawOffered(offered)) => {
            assert_eq!(offered.offerer_player_id, id(1));
        }
        _ => panic!("expected DrawOffered"),
    }
    match &conv::event_to_proto(&envelopes[7]).event {
        Some(proto::game_event::Event::DrawOfferCancelled(cancelled)) => {
            assert_eq!(cancelled.offerer_player_id, id(1));
        }
        _ => panic!("expected DrawOfferCancelled"),
    }
    match &conv::event_to_proto(&envelopes[8]).event {
        Some(proto::game_event::Event::DrawOfferResponded(responded)) => {
            assert!(responded.accepted);
        }
        _ => panic!("expected DrawOfferResponded"),
    }
    match &conv::event_to_proto(&envelopes[9]).event {
        Some(proto::game_event::Event::DrawClaimGranted(granted)) => {
            assert_eq!(granted.rule, proto::DrawRule::ThreefoldRepetition as i32);
        }
        _ => panic!("expected DrawClaimGranted"),
    }
}

// ---------------------------------------------------------------------------
// §9.6: the invitation token leaks only in the GameCreated ack
// ---------------------------------------------------------------------------

#[test]
fn invitation_token_only_leaks_in_the_game_created_ack() {
    let h = Harness::new();
    let created = create(&h, player(1), Color::White, 100);
    let token_bytes = created.token.as_bytes();

    // The ack is the one place the token is delivered (§9.6).
    let ack = CommandAck::GameCreated {
        command_id: command_id(100),
        version: GameVersion(0),
        game_id: created.game_id,
        invitation_token: InvitationToken::new(created.token.clone()),
    };
    let ack_wire = conv::server_ack("r-1", &ack);
    assert!(contains_subslice(&ack_wire.encode_to_vec(), token_bytes));

    // Snapshots never carry it.
    let snapshot = sync(&h, player(1), created.game_id);
    let snapshot_wire = conv::server_snapshot("r-2", &snapshot);
    assert!(!contains_subslice(
        &snapshot_wire.encode_to_vec(),
        token_bytes
    ));

    // Events never carry it.
    for envelope in &h.publisher.events() {
        let wire = conv::event_to_proto(envelope);
        assert!(!contains_subslice(&wire.encode_to_vec(), token_bytes));
    }

    // Errors never carry it.
    let error = expect_err(
        h.registry
            .submit(player(1), &request_sync_cmd(game_id(777))),
    );
    let error_wire = conv::server_error("r-3", &error);
    assert!(!contains_subslice(&error_wire.encode_to_vec(), token_bytes));
}

// ---------------------------------------------------------------------------
// dev-auth: the in-memory verifier is seeded and feature-gated (§9.3)
// ---------------------------------------------------------------------------

#[cfg(feature = "dev-auth")]
#[test]
fn dev_verifier_gates_on_seeded_credentials() {
    use game_server::security::dev::{InMemorySessionVerifier, SeededPlayer};
    use game_server::security::UpgradeRequest;
    use game_server::GameRegistryConfig;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::sync::Arc;

    let verifier = InMemorySessionVerifier::new(vec![SeededPlayer {
        credential: Credential::SessionCookie("alice".to_string()),
        player_id: player(5),
    }]);
    let publisher = Arc::new(RecordingPublisher::default());
    let registry = GameRegistry::new(GameRegistryConfig {
        verifier: Arc::new(verifier),
        publisher,
        rng: Box::new(StdRng::seed_from_u64(1)),
        clock: Arc::new(fixed_time),
    });

    let alice = futures::executor::block_on(registry.upgrade(
        "c-alice",
        &UpgradeRequest {
            credential: Some(Credential::SessionCookie("alice".to_string())),
            game_id_hint: None,
        },
    ))
    .expect("seeded credential must verify");
    assert_eq!(alice.player_id(), player(5));
    assert_eq!(alice.principal().auth_method, AuthMethod::Cookie);

    // An unseeded credential is rejected.
    let eve = futures::executor::block_on(registry.upgrade(
        "c-eve",
        &UpgradeRequest {
            credential: Some(Credential::SessionCookie("eve".to_string())),
            game_id_hint: None,
        },
    ));
    match eve {
        Err(error) => assert_eq!(error.reason, AuthFailureReason::InvalidCredential),
        Ok(_) => panic!("expected InvalidCredential"),
    }
}
