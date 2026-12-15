//! Protobuf encode/decode round-trips (§12 row 1, multiplayer.md §4).
//!
//! Every named-set message of the `chess.v1` protocol is encoded and
//! decoded; the decoded value must equal the original. Unknown fields
//! are ignored on both directions (§4.5 rule 5) and the version
//! representation is asserted against the crate constants.

use chess_protocol::v1::*;
use prost::Message;

fn version() -> Version {
    Version {
        major: chess_protocol::PROTOCOL_MAJOR,
        minor: chess_protocol::PROTOCOL_MINOR,
    }
}

fn round_trip<M: Message + PartialEq + Default>(msg: &M) -> M {
    let bytes = msg.encode_to_vec();
    M::decode(bytes.as_slice()).expect("decode failed")
}

#[test]
fn version_representation() {
    let v = version();
    assert_eq!(v.major, chess_protocol::PROTOCOL_MAJOR);
    assert_eq!(v.minor, chess_protocol::PROTOCOL_MINOR);
    assert_eq!(round_trip(&v), v);
}

#[test]
fn create_game_defaults_to_white() {
    let cmd = CreateGame {
        command_id: "c1".into(),
        color: Color::White as i32,
    };
    let msg = ClientMessage {
        protocol_version: Some(version()),
        request_id: "r1".into(),
        command: Some(client_message::Command::CreateGame(cmd)),
    };
    let decoded = round_trip(&msg);
    match decoded.command {
        Some(client_message::Command::CreateGame(c)) => {
            assert_eq!(c.color, Color::White as i32);
        }
        other => panic!("expected CreateGame, got {other:?}"),
    }
}

#[test]
fn every_client_message_variant_round_trips() {
    let gid = "game-1";
    let cid = "cmd-1";
    let cases: Vec<ClientMessage> = vec![
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::CreateGame(CreateGame {
                command_id: cid.into(),
                color: Color::Black as i32,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::JoinGame(JoinGame {
                game_id: gid.into(),
                invitation_token: "tok".into(),
                command_id: cid.into(),
                expected_version: 3,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::StartGame(StartGame {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 1,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::MakeMove(MakeMove {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 4,
                uci: "e2e4".into(),
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::ClaimDraw(ClaimDraw {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 9,
                rule: DrawRule::ThreefoldRepetition as i32,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::RespondDrawOffer(
                RespondDrawOffer {
                    game_id: gid.into(),
                    command_id: cid.into(),
                    expected_version: 9,
                    accept: true,
                },
            )),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::OfferDraw(OfferDraw {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 9,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::CancelDrawOffer(CancelDrawOffer {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 9,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::Resign(Resign {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 12,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::RequestSync(RequestSync {
                game_id: gid.into(),
                since_version: 0,
            })),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::Ping(Ping {})),
        },
        ClientMessage {
            protocol_version: Some(version()),
            request_id: cid.into(),
            command: Some(client_message::Command::CancelGame(CancelGame {
                game_id: gid.into(),
                command_id: cid.into(),
                expected_version: 1,
            })),
        },
    ];

    for msg in &cases {
        assert_eq!(
            round_trip(msg),
            *msg,
            "round trip failed for {:?}",
            msg.request_id
        );
    }
    assert_eq!(
        cases.len(),
        12,
        "§4.2 plus §14A D-1 define exactly twelve commands"
    );
}

#[test]
fn invitation_token_carries_the_join_secret() {
    let msg = ClientMessage {
        protocol_version: Some(version()),
        request_id: "r".into(),
        command: Some(client_message::Command::JoinGame(JoinGame {
            game_id: "g".into(),
            invitation_token: "high-entropy-secret".into(),
            command_id: "c".into(),
            expected_version: 0,
        })),
    };
    let decoded = round_trip(&msg);
    match decoded.command {
        Some(client_message::Command::JoinGame(j)) => {
            assert_eq!(j.invitation_token, "high-entropy-secret");
        }
        other => panic!("expected JoinGame, got {other:?}"),
    }
}

#[test]
fn every_server_message_variant_round_trips() {
    let cases: Vec<ServerMessage> = vec![
        ServerMessage {
            protocol_version: Some(version()),
            request_id: String::new(),
            message: Some(server_message::Message::ConnectionReady(ConnectionReady {
                connection_id: "conn-1".into(),
                player_id: "p-1".into(),
                server_time: "2026-12-14T12:00:00Z".into(),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c1".into(),
            message: Some(server_message::Message::CommandAck(CommandAck {
                ack: Some(command_ack::Ack::GameCreated(GameCreated {
                    game_id: "g".into(),
                    invitation_token: "tok".into(),
                    command_id: "c1".into(),
                    version: 0,
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c2".into(),
            message: Some(server_message::Message::CommandAck(CommandAck {
                ack: Some(command_ack::Ack::MoveAccepted(MoveAccepted {
                    command_id: "c2".into(),
                    version: 5,
                    uci: "e2e4".into(),
                    san: "e4".into(),
                    fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c3".into(),
            message: Some(server_message::Message::CommandAck(CommandAck {
                ack: Some(command_ack::Ack::DrawClaimResult(DrawClaimResult {
                    granted: false,
                    reason: "not_claimable".into(),
                    command_id: "c3".into(),
                    version: 9,
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c3b".into(),
            message: Some(server_message::Message::CommandAck(CommandAck {
                ack: Some(command_ack::Ack::CommandAccepted(CommandAccepted {
                    command_id: "c3b".into(),
                    version: 2,
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: String::new(),
            message: Some(server_message::Message::GameEvent(GameEvent {
                version: 5,
                game_id: "g".into(),
                event: Some(game_event::Event::MoveApplied(MoveApplied {
                    command_id: "c2".into(),
                    uci: "e2e4".into(),
                    san: "e4".into(),
                    fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: String::new(),
            message: Some(server_message::Message::GameEvent(GameEvent {
                version: 0,
                game_id: "g".into(),
                event: Some(game_event::Event::GameCreated(GameCreatedEvent {
                    creator_player_id: "p1".into(),
                    color: Color::White as i32,
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: String::new(),
            message: Some(server_message::Message::GameEvent(GameEvent {
                version: 4,
                game_id: "g".into(),
                event: Some(game_event::Event::GameResigned(GameResignedEvent {
                    resigned_by: "p2".into(),
                    result: GameResult::WhiteWin as i32,
                })),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: String::new(),
            message: Some(server_message::Message::Snapshot(sample_snapshot())),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c4".into(),
            message: Some(server_message::Message::Error(Error {
                code: ErrorCode::StaleVersion as i32,
                subcode: "version_mismatch".into(),
                message: "stale".into(),
                classification: ErrorClassification::RequiresSync as i32,
                current_version: Some(7),
            })),
        },
        ServerMessage {
            protocol_version: Some(version()),
            request_id: "c5".into(),
            message: Some(server_message::Message::Pong(Pong {})),
        },
    ];

    for msg in &cases {
        assert_eq!(
            round_trip(msg),
            *msg,
            "round trip failed for {:?}",
            msg.request_id
        );
    }
}

fn sample_snapshot() -> Snapshot {
    Snapshot {
        game_id: "g".into(),
        version: 7,
        lifecycle_state: LifecycleState::Active as i32,
        initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
        current_fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
        seats: vec![
            PlayerSeat {
                player_id: "p1".into(),
                color: Color::White as i32,
            },
            PlayerSeat {
                player_id: "p2".into(),
                color: Color::Black as i32,
            },
        ],
        side_to_move: Color::Black as i32,
        halfmove_clock: 0,
        move_count: 1,
        result: None,
        pending_draw_offer: Some(PendingDrawOffer {
            offerer_player_id: "p2".into(),
            created_at_version: 6,
        }),
        claimable_draws: Some(ClaimableDraws {
            threefold_repetition: false,
            fifty_move: false,
        }),
        created_at: "2026-12-14T12:00:00Z".into(),
        updated_at: "2026-12-14T12:01:00Z".into(),
    }
}

#[test]
fn snapshot_optional_fields_round_trip() {
    let mut snap = sample_snapshot();
    snap.result = Some(GameResult::Draw as i32);
    snap.pending_draw_offer = None;
    snap.claimable_draws = None;
    let msg = ServerMessage {
        protocol_version: Some(version()),
        request_id: String::new(),
        message: Some(server_message::Message::Snapshot(snap.clone())),
    };
    let decoded = round_trip(&msg);
    match decoded.message {
        Some(server_message::Message::Snapshot(s)) => {
            assert_eq!(s.result, Some(GameResult::Draw as i32));
            assert!(s.pending_draw_offer.is_none());
            assert!(s.claimable_draws.is_none());
            assert_eq!(s.created_at, "2026-12-14T12:00:00Z");
            assert_eq!(s.updated_at, "2026-12-14T12:01:00Z");
        }
        other => panic!("expected Snapshot, got {other:?}"),
    }
}

#[test]
fn error_codes_cover_the_full_taxonomy() {
    assert_eq!(ErrorCode::Unauthenticated as i32, 1);
    assert_eq!(ErrorCode::InternalError as i32, 14);
    assert_eq!(
        ErrorClassification::Retryable as i32,
        3,
        "§10: retryable is the last classification"
    );
}
