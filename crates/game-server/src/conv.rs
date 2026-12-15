//! Conversions between the domain model (chess-models), chess-core rules
//! types, and the wire protocol (chess-protocol) — §2 rule 3: all such
//! conversions live in `game-server`, never duplicated elsewhere.
//!
//! Also owns the canonical payload hashing used for idempotency recording
//! (§8.2 steps 2–3) and the human-readable `message` generation for wire
//! `Error`s (§10: messages are generated at serialization time and are not
//! part of the typed taxonomy).

use chess_core::{ChessColor, DrawClaimRule};
use chess_models::{Color, GameResult, GameSnapshot, LifecycleState, PendingDrawOffer, PlayerSeat};
use chess_models::{Command, DrawRule, ErrorClassification, ErrorCode, GameError, InvitationToken};
use chess_models::{CommandId, GameId, GameVersion};
use chess_models::{GameEvent, GameEventEnvelope, MoveAcceptance};
use chess_protocol::v1 as proto;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error as err;
use crate::registry::CommandAck;

/// The server's current protocol version, stamped on every `ServerMessage`.
pub(crate) fn protocol_version() -> proto::Version {
    proto::Version {
        major: chess_protocol::PROTOCOL_MAJOR,
        minor: chess_protocol::PROTOCOL_MINOR,
    }
}

// ---------------------------------------------------------------------------
// Enum conversions (model <-> core <-> proto)
// ---------------------------------------------------------------------------

pub(crate) fn color_to_core(color: Color) -> ChessColor {
    match color {
        Color::White => ChessColor::White,
        Color::Black => ChessColor::Black,
    }
}

pub fn color_from_core(color: ChessColor) -> Color {
    match color {
        ChessColor::White => Color::White,
        ChessColor::Black => Color::Black,
    }
}

pub(crate) fn draw_rule_to_core(rule: DrawRule) -> DrawClaimRule {
    match rule {
        DrawRule::ThreefoldRepetition => DrawClaimRule::ThreefoldRepetition,
        DrawRule::FiftyMove => DrawClaimRule::FiftyMove,
    }
}

/// §5.3: the terminal result implied by a chess-core status. Only call on a
/// terminal status ([chess_core::ChessGameStatus::is_terminal]).
pub(crate) fn result_from_status(status: chess_core::ChessGameStatus) -> GameResult {
    match status {
        chess_core::ChessGameStatus::Checkmate { winner } => match winner {
            ChessColor::White => GameResult::WhiteWin,
            ChessColor::Black => GameResult::BlackWin,
        },
        chess_core::ChessGameStatus::Stalemate | chess_core::ChessGameStatus::Draw { .. } => {
            GameResult::Draw
        }
        // Unreachable: callers gate on `is_terminal()`.
        chess_core::ChessGameStatus::Ongoing | chess_core::ChessGameStatus::Check => {
            GameResult::Draw
        }
    }
}

fn color_to_proto(color: Color) -> i32 {
    match color {
        Color::White => proto::Color::White as i32,
        Color::Black => proto::Color::Black as i32,
    }
}

fn color_from_proto(value: i32) -> Result<Color, GameError> {
    match proto::Color::try_from(value) {
        Ok(proto::Color::White) => Ok(Color::White),
        Ok(proto::Color::Black) => Ok(Color::Black),
        _ => Err(err::invalid_command("bad_payload")),
    }
}

fn lifecycle_to_proto(state: LifecycleState) -> i32 {
    match state {
        LifecycleState::WaitingForPlayers => proto::LifecycleState::WaitingForPlayers as i32,
        LifecycleState::Ready => proto::LifecycleState::Ready as i32,
        LifecycleState::Active => proto::LifecycleState::Active as i32,
        LifecycleState::Finished => proto::LifecycleState::Finished as i32,
        LifecycleState::Archived => proto::LifecycleState::Archived as i32,
    }
}

fn result_to_proto(result: GameResult) -> i32 {
    match result {
        GameResult::WhiteWin => proto::GameResult::WhiteWin as i32,
        GameResult::BlackWin => proto::GameResult::BlackWin as i32,
        GameResult::Draw => proto::GameResult::Draw as i32,
        GameResult::Cancelled => proto::GameResult::Cancelled as i32,
    }
}

fn draw_rule_to_proto(rule: DrawRule) -> i32 {
    match rule {
        DrawRule::ThreefoldRepetition => proto::DrawRule::ThreefoldRepetition as i32,
        DrawRule::FiftyMove => proto::DrawRule::FiftyMove as i32,
    }
}

fn draw_rule_from_proto(value: i32) -> Result<DrawRule, GameError> {
    match proto::DrawRule::try_from(value) {
        Ok(proto::DrawRule::ThreefoldRepetition) => Ok(DrawRule::ThreefoldRepetition),
        Ok(proto::DrawRule::FiftyMove) => Ok(DrawRule::FiftyMove),
        _ => Err(err::invalid_command("bad_payload")),
    }
}

fn error_code_to_proto(code: ErrorCode) -> i32 {
    match code {
        ErrorCode::Unauthenticated => proto::ErrorCode::Unauthenticated as i32,
        ErrorCode::NotAuthorized => proto::ErrorCode::NotAuthorized as i32,
        ErrorCode::GameNotFound => proto::ErrorCode::GameNotFound as i32,
        ErrorCode::GameFull => proto::ErrorCode::GameFull as i32,
        ErrorCode::SeatTaken => proto::ErrorCode::SeatTaken as i32,
        ErrorCode::GameNotActive => proto::ErrorCode::GameNotActive as i32,
        ErrorCode::NotYourTurn => proto::ErrorCode::NotYourTurn as i32,
        ErrorCode::StaleVersion => proto::ErrorCode::StaleVersion as i32,
        ErrorCode::IllegalMove => proto::ErrorCode::IllegalMove as i32,
        ErrorCode::DuplicateCommand => proto::ErrorCode::DuplicateCommand as i32,
        ErrorCode::DrawOfferNotPending => proto::ErrorCode::DrawOfferNotPending as i32,
        ErrorCode::InvalidCommand => proto::ErrorCode::InvalidCommand as i32,
        ErrorCode::ProtocolVersionUnsupported => {
            proto::ErrorCode::ProtocolVersionUnsupported as i32
        }
        ErrorCode::InternalError => proto::ErrorCode::InternalError as i32,
    }
}

fn classification_to_proto(classification: ErrorClassification) -> i32 {
    match classification {
        ErrorClassification::Terminal => proto::ErrorClassification::Terminal as i32,
        ErrorClassification::RequiresSync => proto::ErrorClassification::RequiresSync as i32,
        ErrorClassification::Retryable => proto::ErrorClassification::Retryable as i32,
    }
}

/// The human-readable wire message (§10: generated here, never part of the
/// typed taxonomy, never parsed by clients).
fn error_message(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::Unauthenticated => "authentication failed",
        ErrorCode::NotAuthorized => "not authorized",
        ErrorCode::GameNotFound => "game not found",
        ErrorCode::GameFull => "game is full",
        ErrorCode::SeatTaken => "seat taken",
        ErrorCode::GameNotActive => "game is not in the required state",
        ErrorCode::NotYourTurn => "not your turn",
        ErrorCode::StaleVersion => "expected version is stale",
        ErrorCode::IllegalMove => "move rejected",
        ErrorCode::DuplicateCommand => "duplicate command",
        ErrorCode::DrawOfferNotPending => "no matching pending draw offer",
        ErrorCode::InvalidCommand => "invalid command",
        ErrorCode::ProtocolVersionUnsupported => "unsupported protocol version",
        ErrorCode::InternalError => "internal error",
    }
}

// ---------------------------------------------------------------------------
// Wire -> domain: client commands
// ---------------------------------------------------------------------------

fn parse_uuid(raw: &str) -> Result<Uuid, GameError> {
    if raw.is_empty() {
        Err(err::invalid_command("missing_required_field"))
    } else {
        Uuid::parse_str(raw).map_err(|_| err::invalid_command("bad_payload"))
    }
}

/// Convert a decoded wire command into the domain [Command].
pub fn client_command_to_domain(
    command: proto::client_message::Command,
) -> Result<Command, GameError> {
    use proto::client_message::Command as Wire;
    match command {
        Wire::CreateGame(c) => Ok(Command::CreateGame {
            color: color_from_proto(c.color)?,
            command_id: CommandId(parse_uuid(&c.command_id)?),
        }),
        Wire::JoinGame(c) => Ok(Command::JoinGame {
            game_id: GameId(parse_uuid(&c.game_id)?),
            invitation_token: InvitationToken::new(c.invitation_token),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::StartGame(c) => Ok(Command::StartGame {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::MakeMove(c) => Ok(Command::MakeMove {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
            uci: c.uci,
        }),
        Wire::ClaimDraw(c) => Ok(Command::ClaimDraw {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
            rule: draw_rule_from_proto(c.rule)?,
        }),
        Wire::RespondDrawOffer(c) => Ok(Command::RespondDrawOffer {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
            accept: c.accept,
        }),
        Wire::OfferDraw(c) => Ok(Command::OfferDraw {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::CancelDrawOffer(c) => Ok(Command::CancelDrawOffer {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::Resign(c) => Ok(Command::Resign {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::CancelGame(c) => Ok(Command::CancelGame {
            game_id: GameId(parse_uuid(&c.game_id)?),
            command_id: CommandId(parse_uuid(&c.command_id)?),
            expected_version: GameVersion(c.expected_version),
        }),
        Wire::RequestSync(c) => Ok(Command::RequestSync {
            game_id: GameId(parse_uuid(&c.game_id)?),
            since_version: GameVersion(c.since_version),
        }),
        Wire::Ping(_) => Ok(Command::Ping),
    }
}

// ---------------------------------------------------------------------------
// Domain -> wire: acks, events, snapshots, errors
// ---------------------------------------------------------------------------

/// Domain ack -> wire `CommandAck` (§4.4).
pub fn command_ack_to_proto(ack: &CommandAck) -> proto::CommandAck {
    use proto::command_ack::Ack;
    let ack = match ack {
        CommandAck::GameCreated {
            command_id,
            version,
            game_id,
            invitation_token,
        } => Ack::GameCreated(proto::GameCreated {
            game_id: game_id.0.to_string(),
            invitation_token: invitation_token.as_str().to_string(),
            command_id: command_id.0.to_string(),
            version: version.0,
        }),
        CommandAck::MoveAccepted(acceptance) => {
            Ack::MoveAccepted(move_acceptance_to_proto(acceptance))
        }
        CommandAck::DrawClaimResult {
            command_id,
            version,
            granted,
            reason,
        } => Ack::DrawClaimResult(proto::DrawClaimResult {
            granted: *granted,
            reason: reason.clone(),
            command_id: command_id.0.to_string(),
            version: version.0,
        }),
        CommandAck::CommandAccepted {
            command_id,
            version,
        } => Ack::CommandAccepted(proto::CommandAccepted {
            command_id: command_id.0.to_string(),
            version: version.0,
        }),
    };
    proto::CommandAck { ack: Some(ack) }
}

fn move_acceptance_to_proto(acceptance: &MoveAcceptance) -> proto::MoveAccepted {
    proto::MoveAccepted {
        command_id: acceptance.command_id.0.to_string(),
        version: acceptance.version.0,
        uci: acceptance.uci.clone(),
        san: acceptance.san.clone(),
        fen: acceptance.fen.clone(),
    }
}

/// Domain event envelope -> wire `GameEvent` (§4.4: `game_id`/`version`
/// live only in the envelope; `MoveApplied` never repeats the version).
pub fn event_to_proto(envelope: &GameEventEnvelope) -> proto::GameEvent {
    use proto::game_event::Event;
    let event = match &envelope.event {
        GameEvent::MoveApplied(acceptance) => Event::MoveApplied(proto::MoveApplied {
            command_id: acceptance.command_id.0.to_string(),
            uci: acceptance.uci.clone(),
            san: acceptance.san.clone(),
            fen: acceptance.fen.clone(),
        }),
        GameEvent::GameCreated {
            creator_player_id,
            color,
        } => Event::GameCreated(proto::GameCreatedEvent {
            creator_player_id: creator_player_id.0.to_string(),
            color: color_to_proto(*color),
        }),
        GameEvent::GameJoined { player_id, color } => Event::GameJoined(proto::GameJoinedEvent {
            player_id: player_id.0.to_string(),
            color: color_to_proto(*color),
        }),
        GameEvent::GameStarted => Event::GameStarted(proto::GameStartedEvent {}),
        GameEvent::GameCancelled { cancelled_by } => {
            Event::GameCancelled(proto::GameCancelledEvent {
                cancelled_by: cancelled_by.0.to_string(),
            })
        }
        GameEvent::GameResigned {
            resigned_by,
            result,
        } => Event::GameResigned(proto::GameResignedEvent {
            resigned_by: resigned_by.0.to_string(),
            result: result_to_proto(*result),
        }),
        GameEvent::DrawOffered { offerer_player_id } => {
            Event::DrawOffered(proto::DrawOfferedEvent {
                offerer_player_id: offerer_player_id.0.to_string(),
            })
        }
        GameEvent::DrawOfferCancelled { offerer_player_id } => {
            Event::DrawOfferCancelled(proto::DrawOfferCancelledEvent {
                offerer_player_id: offerer_player_id.0.to_string(),
            })
        }
        GameEvent::DrawOfferResponded { accepted } => {
            Event::DrawOfferResponded(proto::DrawOfferRespondedEvent {
                accepted: *accepted,
            })
        }
        GameEvent::DrawClaimGranted { rule } => {
            Event::DrawClaimGranted(proto::DrawClaimGrantedEvent {
                rule: draw_rule_to_proto(*rule),
            })
        }
    };
    proto::GameEvent {
        version: envelope.version.0,
        game_id: envelope.game_id.0.to_string(),
        event: Some(event),
    }
}

/// Domain snapshot -> wire `Snapshot` (§6.2).
pub fn snapshot_to_proto(snapshot: &GameSnapshot) -> proto::Snapshot {
    proto::Snapshot {
        game_id: snapshot.game_id.0.to_string(),
        version: snapshot.version.0,
        lifecycle_state: lifecycle_to_proto(snapshot.lifecycle_state),
        initial_fen: snapshot.initial_fen.clone(),
        current_fen: snapshot.current_fen.clone(),
        seats: snapshot
            .seats
            .iter()
            .map(|seat: &PlayerSeat| proto::PlayerSeat {
                player_id: seat.player_id.0.to_string(),
                color: color_to_proto(seat.color),
            })
            .collect(),
        side_to_move: color_to_proto(snapshot.side_to_move),
        halfmove_clock: snapshot.halfmove_clock,
        move_count: snapshot.move_count,
        result: snapshot.result.map(result_to_proto),
        pending_draw_offer: snapshot
            .pending_draw_offer
            .as_ref()
            .map(|offer: &PendingDrawOffer| proto::PendingDrawOffer {
                offerer_player_id: offer.offerer_player_id.0.to_string(),
                created_at_version: offer.created_at_version.0,
            }),
        claimable_draws: Some(proto::ClaimableDraws {
            threefold_repetition: snapshot.claimable_draws.threefold_repetition,
            fifty_move: snapshot.claimable_draws.fifty_move,
        }),
        created_at: snapshot.created_at.clone(),
        updated_at: snapshot.updated_at.clone(),
    }
}

/// Domain error -> wire `Error` (§10).
pub fn error_to_proto(error: &GameError) -> proto::Error {
    proto::Error {
        code: error_code_to_proto(error.code),
        subcode: error.subcode.clone().unwrap_or_default(),
        message: error_message(error.code).to_string(),
        classification: classification_to_proto(error.classification),
        current_version: error.current_version.map(|v| v.0),
    }
}

// ---------------------------------------------------------------------------
// ServerMessage wrappers (request_id echo rules, §4.4)
// ---------------------------------------------------------------------------

fn server_message(message: proto::server_message::Message) -> proto::ServerMessage {
    proto::ServerMessage {
        protocol_version: Some(protocol_version()),
        request_id: String::new(),
        message: Some(message),
    }
}

/// `CommandAck`: echoes the frame's `request_id`.
pub fn server_ack(request_id: &str, ack: &CommandAck) -> proto::ServerMessage {
    proto::ServerMessage {
        protocol_version: Some(protocol_version()),
        request_id: request_id.to_string(),
        message: Some(proto::server_message::Message::CommandAck(
            command_ack_to_proto(ack),
        )),
    }
}

/// `Error`: echoes the frame's `request_id`.
pub fn server_error(request_id: &str, error: &GameError) -> proto::ServerMessage {
    proto::ServerMessage {
        protocol_version: Some(protocol_version()),
        request_id: request_id.to_string(),
        message: Some(proto::server_message::Message::Error(error_to_proto(error))),
    }
}

/// `Pong`: echoes the frame's `request_id`.
pub fn server_pong(request_id: &str) -> proto::ServerMessage {
    let mut message = server_message(proto::server_message::Message::Pong(proto::Pong {}));
    message.request_id = request_id.to_string();
    message
}

/// `ConnectionReady`: no `request_id` (it precedes any client frame).
pub fn connection_ready(
    session: &crate::session::ConnectionSession,
    server_time: String,
) -> proto::ServerMessage {
    server_message(proto::server_message::Message::ConnectionReady(
        proto::ConnectionReady {
            connection_id: session.connection_id().to_string(),
            player_id: session.player_id().0.to_string(),
            server_time,
        },
    ))
}

/// `Snapshot`: the authoritative state for `RequestSync` (§6.2) and the
/// terminal-state publication of §4.4.
pub fn server_snapshot(request_id: &str, snapshot: &GameSnapshot) -> proto::ServerMessage {
    proto::ServerMessage {
        protocol_version: Some(protocol_version()),
        request_id: request_id.to_string(),
        message: Some(proto::server_message::Message::Snapshot(snapshot_to_proto(
            snapshot,
        ))),
    }
}

// ---------------------------------------------------------------------------
// Canonical payload hashing (§8.2 steps 2–3)
// ---------------------------------------------------------------------------

/// The canonical byte encoding hashed for idempotency recording. Each
/// variant hashes a one-byte tag followed by its fields in declaration
/// order; UUIDs hash as their 16 big-endian bytes. This encoding is an
/// internal server concern (the wire form is Protobuf) and must stay
/// stable across releases for the same protocol major.
///
/// `None` for the non-mutating commands (`Ping`, `RequestSync`), which are
/// never recorded.
pub(crate) fn payload_hash(command: &Command) -> Option<[u8; 32]> {
    let mut hasher = Sha256::new();
    match command {
        Command::CreateGame { color, command_id } => {
            hasher.update(*b"c");
            hasher.update([color_byte(*color)]);
            hasher.update(command_id.0.as_bytes());
        }
        Command::JoinGame {
            game_id,
            invitation_token,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"j");
            hasher.update(game_id.0.as_bytes());
            // The token's wire form joins the hash; the hash itself is
            // all that is ever stored (§9.6).
            hasher.update(invitation_token.as_str().as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::StartGame {
            game_id,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"s");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::MakeMove {
            game_id,
            command_id,
            expected_version,
            uci,
        } => {
            hasher.update(*b"m");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
            hasher.update(uci.as_bytes());
        }
        Command::ClaimDraw {
            game_id,
            command_id,
            expected_version,
            rule,
        } => {
            hasher.update(*b"d");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
            hasher.update([match rule {
                DrawRule::ThreefoldRepetition => 1,
                DrawRule::FiftyMove => 2,
            }]);
        }
        Command::OfferDraw {
            game_id,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"o");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::CancelDrawOffer {
            game_id,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"x");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::RespondDrawOffer {
            game_id,
            command_id,
            expected_version,
            accept,
        } => {
            hasher.update(*b"r");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
            hasher.update([*accept as u8]);
        }
        Command::Resign {
            game_id,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"g");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::CancelGame {
            game_id,
            command_id,
            expected_version,
        } => {
            hasher.update(*b"n");
            hasher.update(game_id.0.as_bytes());
            hasher.update(command_id.0.as_bytes());
            hasher.update(expected_version.0.to_be_bytes());
        }
        Command::RequestSync { .. } | Command::Ping => return None,
    }
    Some(hasher.finalize().into())
}

fn color_byte(color: Color) -> u8 {
    match color {
        Color::White => 0,
        Color::Black => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_hash_distinguishes_variants_and_payloads() {
        let id = CommandId(Uuid::nil());
        let game = GameId(Uuid::from_u128(7));
        let a = Command::MakeMove {
            game_id: game,
            command_id: id,
            expected_version: GameVersion(3),
            uci: "e2e4".into(),
        };
        let b = Command::MakeMove {
            game_id: game,
            command_id: id,
            expected_version: GameVersion(3),
            uci: "d2d4".into(),
        };
        let c = Command::Resign {
            game_id: game,
            command_id: id,
            expected_version: GameVersion(3),
        };
        assert_eq!(payload_hash(&a), payload_hash(&a.clone()));
        assert_ne!(payload_hash(&a), payload_hash(&b));
        assert_ne!(payload_hash(&a), payload_hash(&c));
        assert_eq!(payload_hash(&Command::Ping), None);
        assert_eq!(
            payload_hash(&Command::RequestSync {
                game_id: game,
                since_version: GameVersion(0)
            }),
            None
        );
    }

    #[test]
    fn join_game_hash_covers_token_and_version() {
        let game = GameId(Uuid::from_u128(7));
        let id = CommandId(Uuid::nil());
        let base = Command::JoinGame {
            game_id: game,
            invitation_token: InvitationToken::new("tok"),
            command_id: id,
            expected_version: GameVersion(0),
        };
        let other_token = Command::JoinGame {
            game_id: game,
            invitation_token: InvitationToken::new("tok2"),
            command_id: id,
            expected_version: GameVersion(0),
        };
        let other_version = Command::JoinGame {
            game_id: game,
            invitation_token: InvitationToken::new("tok"),
            command_id: id,
            expected_version: GameVersion(1),
        };
        assert_ne!(payload_hash(&base), payload_hash(&other_token));
        assert_ne!(payload_hash(&base), payload_hash(&other_version));
    }
}
