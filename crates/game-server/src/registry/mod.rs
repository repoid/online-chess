//! The in-memory game registry: the §8.2 command pipeline.
//!
//! [GameRegistry] owns every authoritative game in P3-M2. The pipeline per
//! §8.2 is strictly ordered: idempotency lookup → per-game lock →
//! post-lock idempotency re-lookup → membership → lifecycle →
//! legality/app-state (including turn) → `expected_version` → transition →
//! record → commit → publish. Lock order is always **game lock → registry
//! mutex**, never the reverse; the create path (§8.8) takes the new game's
//! lock before the registry mutex, so `GameCreated` serializes with every
//! later command for that game.
//!
//! Publishing happens **only after** the transition is committed
//! ("durable before visible"); in P3-M2 "committed" means the in-memory
//! transition. Publication runs on the submitting thread while it still
//! holds that game's per-game lock (the registry mutex is released first),
//! so events for one game reach the publisher in commit-version order and
//! a slow publisher never blocks unrelated games. Per-connection fan-out
//! belongs to the transport (P3-M4).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chess_core::{ChessMove, DrawClaimEvaluation, DrawClaimRule};
use chess_models::{Color, GameResult, GameSnapshot, LifecycleState, PendingDrawOffer, PlayerSeat};
use chess_models::{Command, GameError, InvitationToken};
use chess_models::{CommandId, GameId, GameVersion, PlayerId};
use chess_models::{GameEvent, GameEventEnvelope, MoveAcceptance};
use rand::RngCore;
use uuid::Uuid;

use crate::conv;
use crate::error as err;
use crate::security::{AuthError, SessionVerifier, UpgradeRequest};
use crate::session::{ConnectionSession, FrameInput, FrameOutcome};
use crate::tokens;
use crate::version::{self, VersionDecision};

pub mod publisher;
mod state;

pub use publisher::{EventPublisher, Publication};

use state::{GameAggregate, RecordedCommand, RegistryState};

/// The domain ack returned for an accepted command (§4.4).
///
/// Every ack carries its `command_id` and the authoritative post-
/// transition `version`. The three payload variants are the commands whose
/// result carries extra data; every other accepted mutating command
/// returns [CommandAck::CommandAccepted].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandAck {
    /// `CreateGame` (§8.8): the new game's id and the single-use
    /// invitation token, delivered exactly once to the creator.
    GameCreated {
        command_id: CommandId,
        version: GameVersion,
        game_id: GameId,
        invitation_token: InvitationToken,
    },
    /// `MakeMove` (§4.4): the authoritative move record.
    MoveAccepted(MoveAcceptance),
    /// `ClaimDraw` (§5.6): the evaluation outcome. A claim that fails or
    /// is inadmissible is still an *accepted* command with a negative
    /// evaluation, not an error.
    DrawClaimResult {
        command_id: CommandId,
        version: GameVersion,
        granted: bool,
        reason: String,
    },
    /// Any other accepted mutating command.
    CommandAccepted {
        command_id: CommandId,
        version: GameVersion,
    },
}

/// What the registry produced for one frame.
#[derive(Debug, Clone)]
pub enum Submission {
    /// An accepted command's ack (§4.4).
    Acked(CommandAck),
    /// A snapshot in response to `RequestSync` (§6.2).
    Snapshot(GameSnapshot),
    /// A `Pong` (§4.2).
    Pong,
}

/// Construction inputs for [GameRegistry::new]. All fields required.
pub struct GameRegistryConfig {
    /// Upgrade-time credential verification (§9.2).
    pub verifier: Arc<dyn SessionVerifier>,
    /// Sink for committed publications (§8.8 step 13).
    pub publisher: Arc<dyn EventPublisher>,
    /// CSPRNG for invitation tokens (§9.6). Injectable for tests.
    pub rng: Box<dyn RngCore + Send>,
    /// Clock producing RFC 3339 timestamps (§2). Injectable for tests.
    pub clock: Arc<dyn Fn() -> String + Send + Sync>,
}

/// The authoritative in-memory registry (§8.2).
pub struct GameRegistry {
    state: Mutex<RegistryState>,
    verifier: Arc<dyn SessionVerifier>,
    publisher: Arc<dyn EventPublisher>,
    rng: Mutex<Box<dyn RngCore + Send>>,
    clock: Arc<dyn Fn() -> String + Send + Sync>,
}

/// The result of applying one accepted mutating command: the ack to
/// return, the event envelope to publish (if any), and whether the
/// post-transition state is terminal — which additionally publishes the
/// post-transition snapshot at the same version (§4.4 terminal delivery).
struct Applied {
    ack: CommandAck,
    event: Option<GameEventEnvelope>,
    finished: bool,
}

impl GameRegistry {
    pub fn new(config: GameRegistryConfig) -> Self {
        Self {
            state: Mutex::new(RegistryState::default()),
            verifier: config.verifier,
            publisher: config.publisher,
            rng: Mutex::new(config.rng),
            clock: config.clock,
        }
    }

    /// Upgrade-time authentication (§9.1–§9.3): verify the credential
    /// once and produce the connection's session. No registry lock is
    /// held across the await.
    pub async fn upgrade(
        &self,
        connection_id: &str,
        request: &UpgradeRequest,
    ) -> Result<ConnectionSession, AuthError> {
        let principal = self.verifier.verify(request).await?;
        Ok(ConnectionSession::new(connection_id.to_string(), principal))
    }

    /// Handle one inbound frame (§4.4). The protocol version of **every**
    /// frame is validated (D-4) before any command is processed; an
    /// undecodable frame closes the connection with no `Error` message.
    pub fn handle_frame(&self, session: &mut ConnectionSession, frame: FrameInput) -> FrameOutcome {
        let frame = match frame {
            FrameInput::Undecodable => return FrameOutcome::Close(None),
            FrameInput::Decodable(frame) => frame,
        };
        let request_id = frame.request_id.clone();
        if version::check(frame.protocol_version.as_ref()) == VersionDecision::RejectMajorMismatch {
            let error = err::protocol_version_unsupported();
            session.push(conv::server_error(&request_id, &error));
            return FrameOutcome::Close(Some(error));
        }
        let Some(wire) = frame.command else {
            session.push(conv::server_error(
                &request_id,
                &err::invalid_command("missing_required_field"),
            ));
            return FrameOutcome::Continued;
        };
        let command = match conv::client_command_to_domain(wire) {
            Ok(command) => command,
            Err(error) => {
                session.push(conv::server_error(&request_id, &error));
                return FrameOutcome::Continued;
            }
        };
        match self.submit(session.player_id(), &command) {
            Ok(Submission::Acked(ack)) => {
                session.push(conv::server_ack(&request_id, &ack));
            }
            Ok(Submission::Snapshot(snapshot)) => {
                session.push(conv::server_snapshot(&request_id, &snapshot));
            }
            Ok(Submission::Pong) => {
                session.push(conv::server_pong(&request_id));
            }
            Err(error) => {
                session.push(conv::server_error(&request_id, &error));
            }
        }
        FrameOutcome::Continued
    }

    /// Run one domain command through the §8.2 pipeline.
    pub fn submit(&self, player: PlayerId, command: &Command) -> Result<Submission, GameError> {
        match command {
            Command::CreateGame { .. } => self.create_game(player, command),
            Command::Ping => Ok(Submission::Pong),
            Command::RequestSync { game_id, .. } => {
                self.snapshot(player, *game_id).map(Submission::Snapshot)
            }
            _ => self.submit_mutating(player, command),
        }
    }

    /// The current authoritative snapshot (§6.2). `since_version` is not
    /// honoured in P3-M2: the registry always answers with the full
    /// current state (event replay arrives with the transport work,
    /// P3-M4).
    fn snapshot(&self, player: PlayerId, game_id: GameId) -> Result<GameSnapshot, GameError> {
        let state = self.state();
        match state.games.get(&game_id) {
            None => Err(err::game_not_found()),
            Some(aggregate) if aggregate.seat_of(player).is_none() => {
                Err(err::not_authorized("not_seated"))
            }
            Some(aggregate) => Ok(aggregate.snapshot()),
        }
    }

    fn state(&self) -> MutexGuard<'_, RegistryState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The per-game serialization lock for `game_id` (§8.2 step 4). The
    /// `Arc` clone is taken under the registry mutex, then the mutex is
    /// released *before* the game lock is taken — lock order is
    /// game-lock → registry-mutex, never the reverse.
    ///
    /// Every unseen id allocates an entry in `RegistryState::locks`, and
    /// P3-M2 never removes entries, so callers that may be handed an
    /// arbitrary id must preflight existence first (`submit_mutating`
    /// does); concurrent duplicate-`CreateGame` losers (§8.8) can still
    /// orphan one entry per losing racer — a known, accepted limitation.
    fn game_lock(&self, game_id: GameId) -> Arc<Mutex<()>> {
        let mut state = self.state();
        state.locks.entry(game_id).or_default().clone()
    }

    /// §8.8 CreateGame, two-phase: idempotency lookup, generate
    /// id/token/timestamp outside any lock, re-check under the registry
    /// mutex and insert. The plaintext token is stored in the in-memory
    /// response cache only so idempotent replay can re-deliver the
    /// identical ack; durable handling of it arrives with P3-M3.
    fn create_game(&self, player: PlayerId, command: &Command) -> Result<Submission, GameError> {
        let Command::CreateGame { color, command_id } = command else {
            return Err(err::internal());
        };
        let hash = conv::payload_hash(command).ok_or_else(err::internal)?;
        if let Some(recorded) = self
            .state()
            .create_requests
            .get(&(player, *command_id))
            .cloned()
        {
            return replay(recorded, &hash);
        }
        let game_id = GameId(Uuid::new_v4());
        let issued = {
            let mut rng = self.rng.lock().unwrap_or_else(PoisonError::into_inner);
            tokens::generate(&mut *rng)
        };
        let now = (self.clock)();
        // §8.2 ordering: take the new game's per-game lock *before* the
        // registry mutex (lock order game → registry) and hold it across
        // publication, so `GameCreated` is delivered before any later
        // command for this game can commit. `game_lock` reuses an existing
        // entry: a speculative command for this fresh id may already have
        // created one, and every participant must serialize on the same
        // lock.
        let lock = self.game_lock(game_id);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = self.state();
        if let Some(recorded) = state.create_requests.get(&(player, *command_id)).cloned() {
            return replay(recorded, &hash);
        }
        let aggregate = GameAggregate::new(game_id, player, *color, issued.digest, now);
        let ack = CommandAck::GameCreated {
            command_id: *command_id,
            version: aggregate.version,
            game_id,
            invitation_token: InvitationToken::new(issued.wire),
        };
        let envelope = GameEventEnvelope {
            game_id,
            version: aggregate.version,
            event: GameEvent::GameCreated {
                creator_player_id: player,
                color: *color,
            },
        };
        let record = RecordedCommand {
            payload_hash: hash,
            ack: ack.clone(),
        };
        state
            .commands
            .insert((game_id, player, *command_id), record.clone());
        state.create_requests.insert((player, *command_id), record);
        state.games.insert(game_id, aggregate);
        // Step 10: the transition is committed (in-memory) — release the
        // registry mutex, but keep the game lock across publication (step
        // 11) so events for this game reach the publisher in commit order.
        drop(state);
        self.publisher.publish(Publication::Event(envelope));
        Ok(Submission::Acked(ack))
    }

    /// The §8.2 pipeline for mutating commands.
    fn submit_mutating(
        &self,
        player: PlayerId,
        command: &Command,
    ) -> Result<Submission, GameError> {
        let game_id = game_id_of(command).ok_or_else(err::internal)?;
        let command_id = command_id_of(command).ok_or_else(err::internal)?;
        let hash = conv::payload_hash(command).ok_or_else(err::internal)?;
        let key = (game_id, player, command_id);
        // Step 1: pre-lock idempotency lookup.
        if let Some(recorded) = self.state().commands.get(&key).cloned() {
            return replay(recorded, &hash);
        }
        // Preflight existence check (round-34 correction): `game_lock`
        // allocates an entry for every unseen id and P3-M2 never removes
        // entries, so a command for an arbitrary nonexistent game must be
        // rejected *before* the lock is taken — otherwise repeated unknown
        // ids would grow `RegistryState::locks` without bound. P3-M2 has no
        // game-removal path, so a game that exists here still exists after
        // the lock is taken; the post-lock lookup below remains the
        // authoritative check and is retained unchanged.
        if !self.state().games.contains_key(&game_id) {
            return Err(err::game_not_found());
        }
        // Step 2: the per-game serialization lock.
        let lock = self.game_lock(game_id);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        // Step 3: post-lock idempotency re-lookup — a concurrent sender
        // may have committed the same command while this thread waited.
        let mut state = self.state();
        if let Some(recorded) = state.commands.get(&key).cloned() {
            return replay(recorded, &hash);
        }
        let Some(aggregate) = state.games.get_mut(&game_id) else {
            return Err(err::game_not_found());
        };
        // Steps 4–8: membership, lifecycle, legality/app-state,
        // expected_version, transition — all under the game lock.
        let now = (self.clock)();
        let applied = self.apply_mutating(aggregate, player, command, &now)?;
        let Applied {
            ack,
            event,
            finished,
        } = applied;
        // §4.4 terminal delivery: the post-transition snapshot is only
        // published when the transition ended the game.
        let snapshot = if finished {
            Some(aggregate.snapshot())
        } else {
            None
        };
        // Step 9: record for idempotent replay.
        state.commands.insert(
            key,
            RecordedCommand {
                payload_hash: hash,
                ack: ack.clone(),
            },
        );
        // Step 10: the transition is committed (in-memory) — release the
        // registry mutex, but hold the per-game lock across publication
        // (step 11): a concurrent command for this game cannot commit, let
        // alone publish, ahead of this one, so per-game publication order
        // matches commit order.
        drop(state);
        if let Some(event) = event {
            self.publisher.publish(Publication::Event(event));
        }
        if let Some(snapshot) = snapshot {
            self.publisher.publish(Publication::Snapshot(snapshot));
        }
        Ok(Submission::Acked(ack))
    }

    /// Steps 4–8 for a mutating command. `JoinGame`, `RespondDrawOffer`,
    /// and `CancelDrawOffer` are token-/offer-gated and bypass the seat-
    /// membership prelude; every other mutating command requires the
    /// caller to hold a seat (§8.2 step 5).
    fn apply_mutating(
        &self,
        game: &mut GameAggregate,
        player: PlayerId,
        command: &Command,
        now: &str,
    ) -> Result<Applied, GameError> {
        match command {
            Command::JoinGame { .. } => self.apply_join(game, player, command, now),
            Command::RespondDrawOffer { .. } => {
                self.apply_respond_draw_offer(game, player, command, now)
            }
            Command::CancelDrawOffer { .. } => {
                self.apply_cancel_draw_offer(game, player, command, now)
            }
            Command::CreateGame { .. } | Command::Ping | Command::RequestSync { .. } => {
                Err(err::internal())
            }
            _ => {
                let Some(seat) = game.seat_of(player) else {
                    return Err(err::not_authorized("not_seated"));
                };
                self.apply_seated(game, player, seat.color, command, now)
            }
        }
    }

    /// §9.6 / §5.2 JoinGame. The final order (review round 30):
    /// already-seated ⇒ token parse ⇒ digest ⇒ consumed ⇒ lifecycle ⇒
    /// full ⇒ `expected_version` ⇒ assign. Every token failure — invalid,
    /// wrong-game, consumed, or expired-with-lifecycle — is the
    /// indistinguishable `NOT_AUTHORIZED/invalid_invitation`.
    fn apply_join(
        &self,
        game: &mut GameAggregate,
        player: PlayerId,
        command: &Command,
        now: &str,
    ) -> Result<Applied, GameError> {
        let Command::JoinGame {
            invitation_token,
            command_id,
            expected_version,
            ..
        } = command
        else {
            return Err(err::internal());
        };
        if game.seat_of(player).is_some() {
            return Err(err::seat_taken("same_player_both_seats"));
        }
        let invalid = || err::not_authorized("invalid_invitation");
        let raw = tokens::parse_wire(invitation_token.as_str()).ok_or_else(invalid)?;
        if !tokens::constant_time_eq(&tokens::digest_of(&raw), &game.token_digest) {
            return Err(invalid());
        }
        if game.token_consumed {
            return Err(invalid());
        }
        if game.lifecycle != LifecycleState::WaitingForPlayers {
            return Err(invalid());
        }
        // Defensive: a WaitingForPlayers game with two seats cannot exist.
        if game.seats.len() >= 2 {
            return Err(err::game_full("seats_taken"));
        }
        check_version(game, *expected_version)?;
        let color = game
            .free_color()
            .ok_or_else(|| err::game_full("seats_taken"))?;
        game.seats.push(PlayerSeat {
            player_id: player,
            color,
        });
        game.token_consumed = true;
        game.lifecycle = LifecycleState::Ready;
        game.bump(now);
        let ack = CommandAck::CommandAccepted {
            command_id: *command_id,
            version: game.version,
        };
        Ok(accepted(
            game,
            ack,
            GameEvent::GameJoined {
                player_id: player,
                color,
            },
        ))
    }

    /// §5.5 RespondDrawOffer: gated on a pending offer whose offerer is
    /// the *opponent* — no seat-membership or lifecycle prelude; the
    /// pending-offer check is the gate.
    fn apply_respond_draw_offer(
        &self,
        game: &mut GameAggregate,
        player: PlayerId,
        command: &Command,
        now: &str,
    ) -> Result<Applied, GameError> {
        let Command::RespondDrawOffer {
            command_id,
            expected_version,
            accept,
            ..
        } = command
        else {
            return Err(err::internal());
        };
        let pending = game
            .pending_offer
            .ok_or_else(|| err::draw_offer_not_pending("no_pending_offer"))?;
        if pending.offerer_player_id == player {
            return Err(err::draw_offer_not_pending("not_opponent"));
        }
        check_version(game, *expected_version)?;
        game.pending_offer = None;
        game.bump(now);
        if *accept {
            game.lifecycle = LifecycleState::Finished;
            game.result = Some(GameResult::Draw);
        }
        let ack = CommandAck::CommandAccepted {
            command_id: *command_id,
            version: game.version,
        };
        Ok(accepted(
            game,
            ack,
            GameEvent::DrawOfferResponded { accepted: *accept },
        ))
    }

    /// §5.5 CancelDrawOffer: the offerer withdraws their own pending
    /// offer. Like RespondDrawOffer, the pending-offer check is the gate.
    fn apply_cancel_draw_offer(
        &self,
        game: &mut GameAggregate,
        player: PlayerId,
        command: &Command,
        now: &str,
    ) -> Result<Applied, GameError> {
        let Command::CancelDrawOffer {
            command_id,
            expected_version,
            ..
        } = command
        else {
            return Err(err::internal());
        };
        let pending = game
            .pending_offer
            .ok_or_else(|| err::draw_offer_not_pending("no_pending_offer"))?;
        if pending.offerer_player_id != player {
            return Err(err::draw_offer_not_pending("not_opponent"));
        }
        check_version(game, *expected_version)?;
        game.pending_offer = None;
        game.bump(now);
        let ack = CommandAck::CommandAccepted {
            command_id: *command_id,
            version: game.version,
        };
        Ok(accepted(
            game,
            ack,
            GameEvent::DrawOfferCancelled {
                offerer_player_id: player,
            },
        ))
    }

    /// Steps 6–8 for the seat-holding commands: lifecycle, then
    /// legality/app-state (including turn), then `expected_version`,
    /// then the transition (§8.2).
    fn apply_seated(
        &self,
        game: &mut GameAggregate,
        player: PlayerId,
        color: Color,
        command: &Command,
        now: &str,
    ) -> Result<Applied, GameError> {
        match command {
            Command::StartGame {
                command_id,
                expected_version,
                ..
            } => {
                require_ready(game)?;
                // Defensive: Ready is only ever reached with two seats.
                if game.seats.len() < 2 {
                    return Err(err::game_not_active(Some("not_started")));
                }
                check_version(game, *expected_version)?;
                game.lifecycle = LifecycleState::Active;
                game.bump(now);
                let ack = CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: game.version,
                };
                Ok(accepted(game, ack, GameEvent::GameStarted))
            }
            Command::MakeMove {
                command_id,
                expected_version,
                uci,
                ..
            } => {
                require_active(game)?;
                // §8.2 step 9: app state (turn) before expected_version.
                if conv::color_to_core(color) != game.chess.side_to_move() {
                    return Err(err::not_your_turn());
                }
                check_version(game, *expected_version)?;
                let parsed =
                    ChessMove::parse_uci(uci).map_err(|_| err::illegal_move("malformed_uci"))?;
                if !game.chess.is_legal_move(parsed) {
                    return Err(err::illegal_move("not_a_legal_move"));
                }
                // Syntax and legality are both established above, so
                // application cannot fail here.
                game.chess.apply_move(parsed).map_err(|_| err::internal())?;
                // §5.5: any accepted move clears a pending draw offer.
                game.pending_offer = None;
                let san = game
                    .chess
                    .move_count()
                    .checked_sub(1)
                    .and_then(|ply| game.chess.history().san_at(ply))
                    .unwrap_or_default();
                let fen = game.chess.to_fen();
                game.bump(now);
                let acceptance = MoveAcceptance {
                    command_id: *command_id,
                    version: game.version,
                    uci: uci.clone(),
                    san,
                    fen: fen.clone(),
                };
                // §4.4: a terminal move still publishes MoveApplied; the
                // caller additionally publishes the post-transition
                // snapshot at the same version.
                if game.chess.is_terminal() {
                    game.lifecycle = LifecycleState::Finished;
                    game.result = Some(conv::result_from_status(game.chess.status()));
                }
                let ack = CommandAck::MoveAccepted(acceptance.clone());
                Ok(accepted(game, ack, GameEvent::MoveApplied(acceptance)))
            }
            Command::ClaimDraw {
                command_id,
                expected_version,
                rule,
                ..
            } => {
                require_active(game)?;
                check_version(game, *expected_version)?;
                let rule_core = conv::draw_rule_to_core(*rule);
                let evaluation = game
                    .chess
                    .apply_draw_claim(conv::color_to_core(color), rule_core, None)
                    .map_err(|_| err::internal())?;
                match evaluation {
                    DrawClaimEvaluation::Granted { .. } => {
                        game.lifecycle = LifecycleState::Finished;
                        game.result = Some(GameResult::Draw);
                        game.bump(now);
                        let ack = CommandAck::DrawClaimResult {
                            command_id: *command_id,
                            version: game.version,
                            granted: true,
                            reason: draw_reason(rule_core).to_string(),
                        };
                        Ok(accepted(
                            game,
                            ack,
                            GameEvent::DrawClaimGranted { rule: *rule },
                        ))
                    }
                    // §5.6: a failed or inadmissible claim is a processed
                    // command with a negative evaluation — recorded and
                    // acked, but no transition, no version bump, no event.
                    DrawClaimEvaluation::FailedCurrentPosition { .. }
                    | DrawClaimEvaluation::Inadmissible { .. } => Ok(Applied {
                        ack: CommandAck::DrawClaimResult {
                            command_id: *command_id,
                            version: game.version,
                            granted: false,
                            reason: "not_claimable".to_string(),
                        },
                        event: None,
                        finished: false,
                    }),
                    // Unreachable: the server never claims with an
                    // intended move.
                    DrawClaimEvaluation::FailedIntendedMoveLegal { .. } => Err(err::internal()),
                }
            }
            Command::OfferDraw {
                command_id,
                expected_version,
                ..
            } => {
                require_active(game)?;
                // §5.5 / §8.2: the pending-offer app-state check precedes
                // expected_version (roadmap P3-M2 ordering, review round
                // 30), matching RespondDrawOffer.
                if game.pending_offer.is_some() {
                    return Err(err::draw_offer_not_pending("offer_already_pending"));
                }
                check_version(game, *expected_version)?;
                let offered_at = game.version;
                game.pending_offer = Some(PendingDrawOffer {
                    offerer_player_id: player,
                    created_at_version: offered_at,
                });
                game.bump(now);
                let ack = CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: game.version,
                };
                Ok(accepted(
                    game,
                    ack,
                    GameEvent::DrawOffered {
                        offerer_player_id: player,
                    },
                ))
            }
            Command::Resign {
                command_id,
                expected_version,
                ..
            } => {
                require_active(game)?;
                check_version(game, *expected_version)?;
                // §5.3: the resigning player loses; the opponent wins.
                let result = match color {
                    Color::White => GameResult::BlackWin,
                    Color::Black => GameResult::WhiteWin,
                };
                game.lifecycle = LifecycleState::Finished;
                game.result = Some(result);
                game.pending_offer = None;
                game.bump(now);
                let ack = CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: game.version,
                };
                Ok(accepted(
                    game,
                    ack,
                    GameEvent::GameResigned {
                        resigned_by: player,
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
                require_not_started(game)?;
                check_version(game, *expected_version)?;
                game.lifecycle = LifecycleState::Finished;
                game.result = Some(GameResult::Cancelled);
                game.bump(now);
                let ack = CommandAck::CommandAccepted {
                    command_id: *command_id,
                    version: game.version,
                };
                Ok(accepted(
                    game,
                    ack,
                    GameEvent::GameCancelled {
                        cancelled_by: player,
                    },
                ))
            }
            _ => Err(err::internal()),
        }
    }
}

/// Build the [Applied] result for a successful transition: the ack, the
/// event envelope stamped with the *post-transition* version, and whether
/// the game is now terminal (§4.4 terminal delivery).
fn accepted(game: &GameAggregate, ack: CommandAck, event: GameEvent) -> Applied {
    let version = game.version;
    Applied {
        event: Some(GameEventEnvelope {
            game_id: game.game_id,
            version,
            event,
        }),
        finished: game.lifecycle == LifecycleState::Finished,
        ack,
    }
}

/// §8.2 step 3: a recorded command replays its identical ack; a different
/// payload under the same key is `DUPLICATE_COMMAND`.
fn replay(recorded: RecordedCommand, hash: &[u8; 32]) -> Result<Submission, GameError> {
    if recorded.payload_hash != *hash {
        Err(err::duplicate_command("conflicting_payload"))
    } else {
        Ok(Submission::Acked(recorded.ack))
    }
}

fn check_version(game: &GameAggregate, expected: GameVersion) -> Result<(), GameError> {
    if expected.0 != game.version.0 {
        Err(err::stale_version(game.version))
    } else {
        Ok(())
    }
}

/// §5.1: the game must be `Active`.
fn require_active(game: &GameAggregate) -> Result<(), GameError> {
    match game.lifecycle {
        LifecycleState::Active => Ok(()),
        LifecycleState::Finished | LifecycleState::Archived => {
            Err(err::game_not_active(Some("already_finished")))
        }
        _ => Err(err::game_not_active(Some("not_started"))),
    }
}

/// §5.1: StartGame requires `Ready` (both seats filled).
fn require_ready(game: &GameAggregate) -> Result<(), GameError> {
    match game.lifecycle {
        LifecycleState::Ready => Ok(()),
        LifecycleState::WaitingForPlayers => Err(err::game_not_active(Some("not_started"))),
        LifecycleState::Finished | LifecycleState::Archived => {
            Err(err::game_not_active(Some("already_finished")))
        }
        // Active: StartGame was already issued.
        LifecycleState::Active => Err(err::game_not_active(None)),
    }
}

/// §14A D-1: CancelGame requires `WaitingForPlayers` or `Ready`.
fn require_not_started(game: &GameAggregate) -> Result<(), GameError> {
    match game.lifecycle {
        LifecycleState::WaitingForPlayers | LifecycleState::Ready => Ok(()),
        LifecycleState::Active => Err(err::game_not_active(None)),
        LifecycleState::Finished | LifecycleState::Archived => {
            Err(err::game_not_active(Some("already_finished")))
        }
    }
}

fn draw_reason(rule: DrawClaimRule) -> &'static str {
    match rule {
        DrawClaimRule::ThreefoldRepetition => "threefold_repetition",
        DrawClaimRule::FiftyMove => "fifty_move",
    }
}

fn game_id_of(command: &Command) -> Option<GameId> {
    match command {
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
    }
}

fn command_id_of(command: &Command) -> Option<CommandId> {
    match command {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::VerifiedPrincipal;
    use chess_models::DrawRule;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts publications so tests can assert that nothing — or exactly
    /// the expected set — was published, without inspecting payloads.
    #[derive(Default)]
    struct CountingPublisher {
        published: AtomicUsize,
    }

    impl EventPublisher for CountingPublisher {
        fn publish(&self, _publication: Publication) {
            self.published.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// The `submit` pipeline never verifies credentials; this stub fails
    /// loudly if that assumption is ever broken.
    struct UnusedVerifier;

    impl SessionVerifier for UnusedVerifier {
        fn verify<'a>(
            &'a self,
            _request: &'a UpgradeRequest,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<VerifiedPrincipal, AuthError>> + Send + 'a>,
        > {
            unreachable!("the submit pipeline never verifies credentials")
        }
    }

    fn registry(publisher: Arc<CountingPublisher>) -> GameRegistry {
        GameRegistry::new(GameRegistryConfig {
            verifier: Arc::new(UnusedVerifier),
            publisher,
            rng: Box::new(StdRng::seed_from_u64(7)),
            clock: Arc::new(|| "2026-01-01T00:00:00Z".to_string()),
        })
    }

    /// Creates one game and returns its id plus the creator's invitation
    /// token (the only secret the ack carries, §9.6).
    fn create(registry: &GameRegistry, creator: PlayerId) -> (GameId, InvitationToken) {
        let ack = registry
            .submit(
                creator,
                &Command::CreateGame {
                    color: Color::White,
                    command_id: CommandId(Uuid::new_v4()),
                },
            )
            .expect("CreateGame must succeed");
        match ack {
            Submission::Acked(CommandAck::GameCreated {
                game_id,
                invitation_token,
                ..
            }) => (game_id, invitation_token),
            other => panic!("expected GameCreated, got {other:?}"),
        }
    }

    /// Round-34 regression: repeated commands for arbitrary nonexistent
    /// game ids must be rejected with `GAME_NOT_FOUND` *before* any
    /// per-game lock is allocated, and must not mutate existing games,
    /// record idempotency entries, or publish anything.
    #[test]
    fn unknown_game_commands_never_allocate_lock_entries() {
        let publisher = Arc::new(CountingPublisher::default());
        let registry = registry(Arc::clone(&publisher));
        let creator = PlayerId(Uuid::new_v4());
        let (game_id, token) = create(&registry, creator);

        let locks_after_create = registry.state().locks.len();
        let commands_after_create = registry.state().commands.len();
        let published_after_create = publisher.published.load(Ordering::SeqCst);
        let version_after_create = registry.state().games[&game_id].version;

        // Every mutating command variant, against a fresh unknown id each
        // time: the preflight must reject before `game_lock` runs.
        for _ in 0..32 {
            let unknown = GameId(Uuid::new_v4());
            let commands = [
                Command::JoinGame {
                    game_id: unknown,
                    invitation_token: token.clone(),
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
                Command::StartGame {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
                Command::MakeMove {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                    uci: "e2e4".to_string(),
                },
                Command::ClaimDraw {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                    rule: DrawRule::ThreefoldRepetition,
                },
                Command::OfferDraw {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
                Command::CancelDrawOffer {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
                Command::RespondDrawOffer {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                    accept: true,
                },
                Command::Resign {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
                Command::CancelGame {
                    game_id: unknown,
                    command_id: CommandId(Uuid::new_v4()),
                    expected_version: GameVersion(0),
                },
            ];
            for command in &commands {
                let error = registry
                    .submit(creator, command)
                    .expect_err("unknown game must be rejected");
                assert_eq!(error, err::game_not_found());
            }
        }

        // No lock entries for any unknown id, no state mutation, no
        // publication, no idempotency record (rejections are not recorded).
        assert_eq!(registry.state().locks.len(), locks_after_create);
        assert_eq!(registry.state().commands.len(), commands_after_create);
        assert_eq!(
            registry.state().games[&game_id].version,
            version_after_create
        );
        assert_eq!(
            publisher.published.load(Ordering::SeqCst),
            published_after_create
        );
    }

    /// Control: commands for an *existing* game still commit and publish
    /// exactly as before — the preflight must not alter the happy path.
    #[test]
    fn commands_for_existing_games_still_commit_and_publish() {
        let publisher = Arc::new(CountingPublisher::default());
        let registry = registry(Arc::clone(&publisher));
        let creator = PlayerId(Uuid::new_v4());
        let (game_id, _token) = create(&registry, creator);
        assert_eq!(publisher.published.load(Ordering::SeqCst), 1);

        let command_id = CommandId(Uuid::new_v4());
        let ack = registry
            .submit(
                creator,
                &Command::CancelGame {
                    game_id,
                    command_id,
                    expected_version: GameVersion(0),
                },
            )
            .expect("CancelGame on a pending game must succeed");
        match ack {
            Submission::Acked(CommandAck::CommandAccepted {
                command_id: ack_command_id,
                version,
            }) => {
                assert_eq!(ack_command_id, command_id);
                assert_eq!(version, GameVersion(1));
            }
            other => panic!("expected CommandAccepted, got {other:?}"),
        }
        assert_eq!(registry.state().games[&game_id].version, GameVersion(1));
        // GameCreated event (§8.8) plus the terminal Event and Snapshot at
        // version 1 (§4.4 terminal delivery).
        assert_eq!(publisher.published.load(Ordering::SeqCst), 3);
        // The existing game still reuses its single lock entry.
        assert_eq!(registry.state().locks.len(), 1);
    }
}
