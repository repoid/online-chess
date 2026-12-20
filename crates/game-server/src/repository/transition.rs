//! The pure §8.2 transition and reconstruction logic, shared by every
//! repository adapter (P3-M3.2 extraction, plan §13 M3).
//!
//! [apply] runs the candidate-transition computation (§8.2 step 10)
//! against the locked record — the same ordering, the same subcodes, the
//! same accepted-no-op semantics as the registry's mutating pipeline — and
//! returns an [Applied]: the ack to return, the event envelope to persist
//! as notification intent (§4.4/§5.1), and whether the post-transition
//! state is terminal, which additionally persists a snapshot at the same
//! version (§5.1 step 11, AM-1). It performs no I/O and takes no locks: the
//! adapter owns the transaction boundary (§14A D-9), calling [apply] under
//! its row lock and persisting the returned data atomically with the
//! transition, move rows, command record, and notification intent.
//!
//! [ack_version] reports the version an ack carries (§4.4) and [ids_of]
//! extracts `(game_id, command_id)` from the mutating commands; both are
//! adapter-facing. Everything else here is private to the adapter
//! boundary.

use chess_core::{ChessGame, ChessMove, DrawClaimEvaluation, DrawClaimRule};
use chess_models::{
    ClaimableDraws, Color, Command, CommandId, GameEvent, GameEventEnvelope, GameId, GameMove,
    GameRecord, GameResult, GameSnapshot, GameVersion, LifecycleState, MoveAcceptance,
    PendingDrawOffer, PlayerId, PlayerSeat,
};

use crate::registry::CommandAck;
use crate::{conv, error as err, tokens};

use super::RepoError;

/// The result of a successful transition (§8.2 step 10). Mirrors the
/// registry's internal `Applied`: the ack to return, the event envelope to
/// persist as notification intent (§4.4/§5.1), and whether the
/// post-transition state is terminal — in which case the adapter additionally
/// persists a snapshot at the same version (§5.1 step 11, AM-1).
///
/// `event` is `None` exactly for a failed draw claim: a processed command
/// with a negative evaluation (§5.6) carries no transition, no version bump,
/// and therefore no notification intent.
pub(crate) struct Applied {
    pub ack: CommandAck,
    pub event: Option<GameEventEnvelope>,
    pub finished: bool,
}

/// Build the [Applied] for a successful transition: the ack, the event
/// envelope stamped with the *post-transition* `game_id` and `version`
/// (§4.4), and whether the game is now terminal (§5.1 step 11).
fn accepted(record: &GameRecord, ack: CommandAck, event: GameEvent) -> Applied {
    Applied {
        ack,
        event: Some(GameEventEnvelope {
            game_id: record.game_id,
            version: record.version,
            event,
        }),
        finished: record.lifecycle_state == LifecycleState::Finished,
    }
}

/// Steps 4–8 of §8.2 against the locked record, mirroring
/// [GameRegistry](crate::GameRegistry)::apply_mutating exactly: the
/// same ordering, the same subcodes, the same accepted-no-op semantics.
pub(crate) fn apply(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<Applied, RepoError> {
    match command {
        Command::JoinGame { .. } => apply_join(record, actor, command, now),
        Command::RespondDrawOffer { .. } => apply_respond_draw_offer(record, actor, command, now),
        Command::CancelDrawOffer { .. } => apply_cancel_draw_offer(record, actor, command, now),
        Command::CreateGame { .. } | Command::Ping | Command::RequestSync { .. } => {
            Err(RepoError::Rejected(err::internal()))
        }
        _ => {
            let Some(seat) = seat_of(record, actor) else {
                return Err(RepoError::Rejected(err::not_authorized("not_seated")));
            };
            apply_seated(record, actor, seat.color, command, now)
        }
    }
}

/// §9.6/§5.2 JoinGame — the registry's final order (review round 30):
/// already-seated ⇒ token parse ⇒ digest ⇒ consumed ⇒ lifecycle ⇒ full
/// ⇒ `expected_version` ⇒ assign. Every token failure is the
/// indistinguishable `NOT_AUTHORIZED/invalid_invitation`.
///
/// The registry tracks a separate `token_consumed` flag; the record has
/// none, so consumedness is derived from the lifecycle state: a game
/// past `WaitingForPlayers` has a consumed token (§9.6).
fn apply_join(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<Applied, RepoError> {
    let Command::JoinGame {
        invitation_token,
        command_id,
        expected_version,
        ..
    } = command
    else {
        return Err(RepoError::Rejected(err::internal()));
    };
    if seat_of(record, actor).is_some() {
        return Err(RepoError::Rejected(err::seat_taken(
            "same_player_both_seats",
        )));
    }
    let invalid = || RepoError::Rejected(err::not_authorized("invalid_invitation"));
    let raw = tokens::parse_wire(invitation_token.as_str()).ok_or_else(invalid)?;
    if !tokens::constant_time_eq(&tokens::digest_of(&raw), &record.invitation_token_hash) {
        return Err(invalid());
    }
    if record.lifecycle_state != LifecycleState::WaitingForPlayers {
        return Err(invalid());
    }
    // Defensive: a WaitingForPlayers game with two seats cannot exist.
    if record.seats.len() >= 2 {
        return Err(RepoError::Rejected(err::game_full("seats_taken")));
    }
    check_version(record, *expected_version)?;
    let color =
        free_color(record).ok_or_else(|| RepoError::Rejected(err::game_full("seats_taken")))?;
    record.seats.push(PlayerSeat {
        player_id: actor,
        color,
    });
    record.lifecycle_state = LifecycleState::Ready;
    bump(record, now);
    Ok(accepted(
        record,
        CommandAck::CommandAccepted {
            command_id: *command_id,
            version: record.version,
        },
        GameEvent::GameJoined {
            player_id: actor,
            color,
        },
    ))
}

/// §5.5 RespondDrawOffer — gated on a pending offer whose offerer is the
/// *opponent*; no seat-membership or lifecycle prelude.
fn apply_respond_draw_offer(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<Applied, RepoError> {
    let Command::RespondDrawOffer {
        command_id,
        expected_version,
        accept,
        ..
    } = command
    else {
        return Err(RepoError::Rejected(err::internal()));
    };
    let Some(offer) = record.pending_draw_offer else {
        return Err(RepoError::Rejected(err::draw_offer_not_pending(
            "no_pending_offer",
        )));
    };
    if offer.offerer_player_id == actor {
        return Err(RepoError::Rejected(err::draw_offer_not_pending(
            "not_opponent",
        )));
    }
    check_version(record, *expected_version)?;
    // §5.5 rule 5/§12: the response clears the offer in the same
    // transaction as the version bump.
    record.pending_draw_offer = None;
    bump(record, now);
    if *accept {
        record.lifecycle_state = LifecycleState::Finished;
        record.result = Some(GameResult::Draw);
        record.finished_at = Some(now.to_string());
    }
    Ok(accepted(
        record,
        CommandAck::CommandAccepted {
            command_id: *command_id,
            version: record.version,
        },
        GameEvent::DrawOfferResponded { accepted: *accept },
    ))
}

/// §5.5 CancelDrawOffer — the offerer withdraws their own pending offer.
fn apply_cancel_draw_offer(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<Applied, RepoError> {
    let Command::CancelDrawOffer {
        command_id,
        expected_version,
        ..
    } = command
    else {
        return Err(RepoError::Rejected(err::internal()));
    };
    let Some(offer) = record.pending_draw_offer else {
        return Err(RepoError::Rejected(err::draw_offer_not_pending(
            "no_pending_offer",
        )));
    };
    if offer.offerer_player_id != actor {
        return Err(RepoError::Rejected(err::draw_offer_not_pending(
            "not_opponent",
        )));
    }
    check_version(record, *expected_version)?;
    // §5.5 rule 3/§12: the withdrawal clears the offer in the same
    // transaction as the version bump.
    record.pending_draw_offer = None;
    bump(record, now);
    Ok(accepted(
        record,
        CommandAck::CommandAccepted {
            command_id: *command_id,
            version: record.version,
        },
        GameEvent::DrawOfferCancelled {
            offerer_player_id: actor,
        },
    ))
}

/// Steps 6–8 for the seat-holding commands — mirrors the registry's
/// apply_seated arm for arm.
fn apply_seated(
    record: &mut GameRecord,
    actor: PlayerId,
    color: Color,
    command: &Command,
    now: &str,
) -> Result<Applied, RepoError> {
    match command {
        Command::StartGame {
            command_id,
            expected_version,
            ..
        } => {
            require_ready(record)?;
            // Defensive: Ready is only ever reached with two seats.
            if record.seats.len() < 2 {
                return Err(RepoError::Rejected(err::game_not_active(Some(
                    "not_started",
                ))));
            }
            check_version(record, *expected_version)?;
            record.lifecycle_state = LifecycleState::Active;
            bump(record, now);
            Ok(accepted(
                record,
                CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: record.version,
                },
                GameEvent::GameStarted,
            ))
        }
        Command::MakeMove {
            command_id,
            expected_version,
            uci,
            ..
        } => {
            require_active(record)?;
            let mut chess = reconstruct(record)?;
            // §8.2 step 9: app state (turn) before expected_version.
            if conv::color_to_core(color) != chess.side_to_move() {
                return Err(RepoError::Rejected(err::not_your_turn()));
            }
            check_version(record, *expected_version)?;
            let parsed = ChessMove::parse_uci(uci)
                .map_err(|_| RepoError::Rejected(err::illegal_move("malformed_uci")))?;
            if !chess.is_legal_move(parsed) {
                return Err(RepoError::Rejected(err::illegal_move("not_a_legal_move")));
            }
            // Syntax and legality are both established above, so
            // application cannot fail here.
            chess
                .apply_move(parsed)
                .map_err(|_| RepoError::Persistence("legal move failed to apply".to_string()))?;
            // §5.5: any accepted move clears a pending draw offer.
            record.pending_draw_offer = None;
            let san = chess
                .move_count()
                .checked_sub(1)
                .and_then(|ply| chess.history().san_at(ply))
                .unwrap_or_default();
            let fen = chess.to_fen();
            record.moves.push(GameMove {
                ply: record.moves.len() as u32 + 1,
                uci: uci.clone(),
                san: Some(san.clone()),
                created_at: now.to_string(),
            });
            bump(record, now);
            if chess.is_terminal() {
                record.lifecycle_state = LifecycleState::Finished;
                record.result = Some(conv::result_from_status(chess.status()));
                record.finished_at = Some(now.to_string());
            }
            let acceptance = MoveAcceptance {
                command_id: *command_id,
                version: record.version,
                uci: uci.clone(),
                san,
                fen,
            };
            // §4.4: a terminal move still publishes MoveApplied; the caller
            // additionally persists the post-transition snapshot at the
            // same version.
            Ok(accepted(
                record,
                CommandAck::MoveAccepted(acceptance.clone()),
                GameEvent::MoveApplied(acceptance),
            ))
        }
        Command::ClaimDraw {
            command_id,
            expected_version,
            rule,
            ..
        } => {
            require_active(record)?;
            check_version(record, *expected_version)?;
            let rule_core = conv::draw_rule_to_core(*rule);
            let mut chess = reconstruct(record)?;
            let evaluation = chess
                .apply_draw_claim(conv::color_to_core(color), rule_core, None)
                .map_err(|_| RepoError::Persistence("draw claim evaluation failed".to_string()))?;
            match evaluation {
                DrawClaimEvaluation::Granted { .. } => {
                    // §5.5 rule 6/§12: a granted claim terminates the
                    // game and clears any pending offer in the same
                    // transaction — no stale offer may survive.
                    record.pending_draw_offer = None;
                    record.lifecycle_state = LifecycleState::Finished;
                    record.result = Some(GameResult::Draw);
                    record.finished_at = Some(now.to_string());
                    bump(record, now);
                    Ok(accepted(
                        record,
                        CommandAck::DrawClaimResult {
                            command_id: *command_id,
                            version: record.version,
                            granted: true,
                            reason: draw_reason(rule_core).to_string(),
                        },
                        GameEvent::DrawClaimGranted { rule: *rule },
                    ))
                }
                // §5.6: a failed or inadmissible claim is a processed
                // command with a negative evaluation — recorded and
                // acked, but no transition, no version bump, no event
                // (D-6: the recorded resulting_version is the unchanged
                // version; the outbox carries no row for it).
                DrawClaimEvaluation::FailedCurrentPosition { .. }
                | DrawClaimEvaluation::Inadmissible { .. } => Ok(Applied {
                    ack: CommandAck::DrawClaimResult {
                        command_id: *command_id,
                        version: record.version,
                        granted: false,
                        reason: "not_claimable".to_string(),
                    },
                    event: None,
                    finished: false,
                }),
                // Unreachable: the server never claims with an intended move.
                DrawClaimEvaluation::FailedIntendedMoveLegal { .. } => {
                    Err(RepoError::Rejected(err::internal()))
                }
            }
        }
        Command::OfferDraw {
            command_id,
            expected_version,
            ..
        } => {
            require_active(record)?;
            // §5.5/§8.2: the pending-offer app-state check precedes
            // expected_version, matching the registry.
            if record.pending_draw_offer.is_some() {
                return Err(RepoError::Rejected(err::draw_offer_not_pending(
                    "offer_already_pending",
                )));
            }
            check_version(record, *expected_version)?;
            // §5.5 rule 8/§12: the offer is durable record state — the
            // offerer must be seated (the apply_seated prelude already
            // seated the actor; [set_pending_offer] enforces the
            // invariant at the single write point).
            set_pending_offer(record, actor, record.version)?;
            bump(record, now);
            Ok(accepted(
                record,
                CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: record.version,
                },
                GameEvent::DrawOffered {
                    offerer_player_id: actor,
                },
            ))
        }
        Command::Resign {
            command_id,
            expected_version,
            ..
        } => {
            require_active(record)?;
            check_version(record, *expected_version)?;
            // §5.3: the resigning player loses; the opponent wins.
            let result = match color {
                Color::White => GameResult::BlackWin,
                Color::Black => GameResult::WhiteWin,
            };
            record.lifecycle_state = LifecycleState::Finished;
            record.result = Some(result);
            record.finished_at = Some(now.to_string());
            // §5.5 rule 9/§12: termination clears any pending offer in
            // the same transaction as the version bump.
            record.pending_draw_offer = None;
            bump(record, now);
            Ok(accepted(
                record,
                CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: record.version,
                },
                GameEvent::GameResigned {
                    resigned_by: actor,
                    result,
                },
            ))
        }
        Command::CancelGame {
            command_id,
            expected_version,
            ..
        } => {
            // §14A D-1: cancellable while WaitingForPlayers or Ready.
            require_not_started(record)?;
            check_version(record, *expected_version)?;
            record.lifecycle_state = LifecycleState::Finished;
            record.result = Some(GameResult::Cancelled);
            record.finished_at = Some(now.to_string());
            bump(record, now);
            Ok(accepted(
                record,
                CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: record.version,
                },
                GameEvent::GameCancelled {
                    cancelled_by: actor,
                },
            ))
        }
        _ => Err(RepoError::Rejected(err::internal())),
    }
}

// ---------------------------------------------------------------------
// Helpers — local mirrors of the registry's private helpers.
// ---------------------------------------------------------------------

fn seat_of(record: &GameRecord, player: PlayerId) -> Option<&PlayerSeat> {
    record.seats.iter().find(|seat| seat.player_id == player)
}

fn free_color(record: &GameRecord) -> Option<Color> {
    [Color::White, Color::Black]
        .into_iter()
        .find(|color| !record.seats.iter().any(|seat| seat.color == *color))
}

/// §12 write point for the pending draw offer: sets it on the record,
/// enforcing the **offerer-is-seated** invariant — the transaction-level
/// equivalent of the composite FK the durable adapters carry. Reached
/// from the `apply_seated` prelude (which already seated the actor), so
/// the rejection is defensive: an unseated actor never arrives here
/// through `commit_transition`.
pub(super) fn set_pending_offer(
    record: &mut GameRecord,
    actor: PlayerId,
    created_at_version: GameVersion,
) -> Result<(), RepoError> {
    if seat_of(record, actor).is_none() {
        return Err(RepoError::Rejected(err::not_authorized("not_seated")));
    }
    record.pending_draw_offer = Some(PendingDrawOffer {
        offerer_player_id: actor,
        created_at_version,
    });
    Ok(())
}

fn check_version(record: &GameRecord, expected: GameVersion) -> Result<(), RepoError> {
    if expected.0 != record.version.0 {
        return Err(RepoError::Rejected(err::stale_version(record.version)));
    }
    Ok(())
}

/// The version bump (§6.1): exactly +1 per accepted state-changing
/// command; `updated_at` follows the injected clock.
fn bump(record: &mut GameRecord, now: &str) {
    record.version = GameVersion(record.version.0 + 1);
    record.updated_at = now.to_string();
}

/// §5.1: the game must be `Active`.
fn require_active(record: &GameRecord) -> Result<(), RepoError> {
    match record.lifecycle_state {
        LifecycleState::Active => Ok(()),
        LifecycleState::Finished | LifecycleState::Archived => Err(RepoError::Rejected(
            err::game_not_active(Some("already_finished")),
        )),
        _ => Err(RepoError::Rejected(err::game_not_active(Some(
            "not_started",
        )))),
    }
}

/// §5.1: StartGame requires `Ready` (both seats filled).
fn require_ready(record: &GameRecord) -> Result<(), RepoError> {
    match record.lifecycle_state {
        LifecycleState::Ready => Ok(()),
        LifecycleState::WaitingForPlayers => Err(RepoError::Rejected(err::game_not_active(Some(
            "not_started",
        )))),
        LifecycleState::Finished | LifecycleState::Archived => Err(RepoError::Rejected(
            err::game_not_active(Some("already_finished")),
        )),
        // Active: StartGame was already issued.
        LifecycleState::Active => Err(RepoError::Rejected(err::game_not_active(None))),
    }
}

/// §14A D-1: CancelGame requires `WaitingForPlayers` or `Ready`.
fn require_not_started(record: &GameRecord) -> Result<(), RepoError> {
    match record.lifecycle_state {
        LifecycleState::WaitingForPlayers | LifecycleState::Ready => Ok(()),
        LifecycleState::Active => Err(RepoError::Rejected(err::game_not_active(None))),
        LifecycleState::Finished | LifecycleState::Archived => Err(RepoError::Rejected(
            err::game_not_active(Some("already_finished")),
        )),
    }
}

/// Rebuild the authoritative position from the record (§7.5): the UCI
/// list replayed from `initial_fen`. SAN is never read. A corrupt row is
/// a persistence failure, not a client fault.
pub(crate) fn reconstruct(record: &GameRecord) -> Result<ChessGame, RepoError> {
    let mut moves = Vec::with_capacity(record.moves.len());
    for row in &record.moves {
        let parsed = ChessMove::parse_uci(&row.uci).map_err(|_| {
            RepoError::Persistence(format!("stored move row has invalid UCI: {}", row.uci))
        })?;
        moves.push(parsed);
    }
    ChessGame::reconstruct_from_fen(&record.initial_fen, &moves)
        .map_err(|error| RepoError::Persistence(format!("record reconstruction failed: {error}")))
}

/// The §6.2 snapshot of a stored record — the adapter-facing projection
/// used for the terminal notification intent (§5.1 step 11, AM-1) and for
/// the registration snapshot (§8.1 AM-4). `claimable_draws` is computed
/// only while the game is `Active` (mirrors the registry's aggregate
/// snapshot): a finished or not-yet-started game reports the default.
pub(crate) fn snapshot(record: &GameRecord) -> Result<GameSnapshot, RepoError> {
    let chess = reconstruct(record)?;
    let claimable_draws = if record.lifecycle_state == LifecycleState::Active {
        let rules = chess.claimable_draws();
        ClaimableDraws {
            threefold_repetition: rules.contains(&DrawClaimRule::ThreefoldRepetition),
            fifty_move: rules.contains(&DrawClaimRule::FiftyMove),
        }
    } else {
        ClaimableDraws::default()
    };
    Ok(GameSnapshot {
        game_id: record.game_id,
        version: record.version,
        lifecycle_state: record.lifecycle_state,
        initial_fen: record.initial_fen.clone(),
        current_fen: chess.to_fen(),
        seats: record.seats.clone(),
        side_to_move: crate::conv::color_from_core(chess.side_to_move()),
        halfmove_clock: chess.halfmove_clock(),
        move_count: chess.move_count() as u32,
        result: record.result,
        pending_draw_offer: record.pending_draw_offer,
        claimable_draws,
        created_at: record.created_at.clone(),
        updated_at: record.updated_at.clone(),
    })
}

/// The version an ack reports (§4.4: every ack carries it).
pub(crate) fn ack_version(ack: &CommandAck) -> GameVersion {
    match ack {
        CommandAck::GameCreated { version, .. } => *version,
        CommandAck::MoveAccepted(acceptance) => acceptance.version,
        CommandAck::DrawClaimResult { version, .. } => *version,
        CommandAck::CommandAccepted { version, .. } => *version,
    }
}

/// `(game_id, command_id)` for the mutating commands of an existing game.
/// `None` for `CreateGame`/`Ping`/`RequestSync` — those never reach
/// `commit_transition` (§7.2), so reaching here with them is a contract
/// violation.
pub(crate) fn ids_of(command: &Command) -> Option<(GameId, CommandId)> {
    let game_id = match command {
        Command::CreateGame { .. } | Command::Ping => None,
        Command::JoinGame { game_id, .. }
        | Command::StartGame { game_id, .. }
        | Command::MakeMove { game_id, .. }
        | Command::ClaimDraw { game_id, .. }
        | Command::OfferDraw { game_id, .. }
        | Command::CancelDrawOffer { game_id, .. }
        | Command::RespondDrawOffer { game_id, .. }
        | Command::Resign { game_id, .. }
        | Command::CancelGame { game_id, .. }
        | Command::RequestSync { game_id, .. } => Some(*game_id),
    };
    let command_id = match command {
        Command::CreateGame { command_id, .. }
        | Command::JoinGame { command_id, .. }
        | Command::StartGame { command_id, .. }
        | Command::MakeMove { command_id, .. }
        | Command::ClaimDraw { command_id, .. }
        | Command::OfferDraw { command_id, .. }
        | Command::CancelDrawOffer { command_id, .. }
        | Command::RespondDrawOffer { command_id, .. }
        | Command::Resign { command_id, .. }
        | Command::CancelGame { command_id, .. } => Some(*command_id),
        Command::RequestSync { .. } | Command::Ping => None,
    };
    Some((game_id?, command_id?))
}

fn draw_reason(rule: DrawClaimRule) -> &'static str {
    match rule {
        DrawClaimRule::ThreefoldRepetition => "threefold_repetition",
        DrawClaimRule::FiftyMove => "fifty_move",
    }
}
