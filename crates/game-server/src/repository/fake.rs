//! In-memory fake [GameRepository] for P3-M3.1 unit tests only.
//!
//! This is a **test implementation**, not evidence that PostgreSQL
//! locking, transaction isolation, atomicity, uniqueness, or restart
//! durability works — those belong to later milestones and
//! real-PostgreSQL tests.
//!
//! The fake mirrors the §8.2 pipeline ordering of the in-memory
//! [GameRegistry](crate::GameRegistry) exactly — same rejection
//! subcodes, same accepted-no-op semantics, same idempotency/replay
//! behavior — so the interface and type contracts are exercised against
//! realistic behavior. A single `Mutex<FakeState>` substitutes for the
//! §8.2 step-4 row lock: because the whole state is guarded by one
//! lock, the pre-lock and post-lock idempotency lookups collapse into
//! one post-lock lookup.
//!
//! Deliberate limitations (documented, not hidden):
//! - `invitation_token_encrypted` is always `None` (no AES-GCM in
//!   M3.1b; the encrypted recovery envelope is §8.8 adapter work —
//!   P3-M3.2/M3.3).
//! - The fake holds the **plaintext** invitation token in its in-memory
//!   `create_requests` row (wrapped in the redacting
//!   [InvitationToken](chess_models::InvitationToken)) so a
//!   same-key/same-payload replay can return the **original** token
//!   value within the instance's lifetime (ADR-0005 rev. 4 §11 semantic
//!   replay; the P3-M2 registry's transient accepted-command ack cache
//!   is the documented precedent). It is never serialized, logged, or
//!   echoed, and it is **not** durable: a process restart loses it, and
//!   post-restart token recovery is durable-adapter evidence
//!   (P3-M3.2/M3.3), never a fake claim.
//! - `result_reason` is always `None`: the registry aggregate does not
//!   track one, and populating it is a writer/adapter concern.
//! - Command records store the decoded ack by value instead of the
//!   §7.3b versioned JSON `ack_payload` envelope (envelope encoding,
//!   strict decode, and fail-closed rules are adapter work).
//!
//! Pending draw offers (§5.5, ADR-0005 rev. 4 §12) **are** part of
//! [GameRecord] here: `pending_draw_offer` is stored with the record,
//! reconstructed by `load_game`/`load_active_games`, and cleared in the
//! same transaction as every clearing transition's version bump and
//! command record. [shared_handle](FakeGameRepository::shared_handle)
//! proves reconstruction over **explicitly shared in-memory state
//! only** — it is not a process-restart durability claim, and it is not
//! evidence that invitation tokens survive a restart.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chess_core::{ChessGame, ChessMove, DrawClaimEvaluation, DrawClaimRule};
use chess_models::{
    Color, Command, CommandId, GameId, GameMove, GameRecord, GameResult, GameVersion,
    InvitationToken, LifecycleState, MoveAcceptance, PendingDrawOffer, PlayerId, PlayerSeat,
};
use rand::rngs::StdRng;
use rand::{RngCore, SeedableRng};
use uuid::Uuid;

use crate::registry::CommandAck;
use crate::{conv, error as err, tokens};

use super::{CommitResult, CreateGameRequest, CreatedGame, GameRepository, RepoError, Transition};

/// One `game_commands` row (§7.3), in-memory form.
#[derive(Clone, Debug)]
struct StoredCommand {
    payload_hash: [u8; 32],
    ack: CommandAck,
    /// The version the recorded ack reports — for an accepted no-op the
    /// **unchanged** version (D-6), so `ack.version == resulting_version`
    /// always holds.
    resulting_version: GameVersion,
}

/// One `create_requests` row (§8.8), in-memory form. No ack is stored:
/// `CommandAck::GameCreated` is never persisted (§7.3b security
/// invariant); the caller reconstructs it from the [CreatedGame] result.
/// The **plaintext** token is held here — wrapped in the redacting
/// [InvitationToken](chess_models::InvitationToken) — so a
/// same-key/same-payload replay can return the **original** token value
/// within this instance's lifetime (ADR-0005 rev. 4 §11 semantic replay;
/// the P3-M2 registry's transient accepted-command ack cache is the
/// documented precedent). Transient memory only: never serialized,
/// logged, or echoed — and **not** durable, so post-restart token
/// recovery stays durable-adapter evidence (P3-M3.2/M3.3).
#[derive(Clone, Debug)]
struct StoredCreateRequest {
    payload_hash: [u8; 32],
    game_id: GameId,
    invitation_token: InvitationToken,
}

#[derive(Default)]
struct FakeState {
    games: HashMap<GameId, GameRecord>,
    commands: HashMap<(GameId, PlayerId, CommandId), StoredCommand>,
    create_requests: HashMap<(PlayerId, CommandId), StoredCreateRequest>,
}

/// The test-only in-memory [GameRepository].
///
/// The state is shared through an [Arc], so
/// [shared_handle](FakeGameRepository::shared_handle) can hand out a
/// second handle over the **same** state — the acceptance test for
/// record reconstruction uses it deliberately; it is shared test state,
/// not a restart.
pub struct FakeGameRepository {
    state: Arc<Mutex<FakeState>>,
    clock: Arc<dyn Fn() -> String + Send + Sync>,
    /// CSPRNG for repository-generated invitation tokens (§9.6),
    /// injected for deterministic tests — same pattern as the registry's
    /// [GameRegistryConfig](crate::GameRegistryConfig).
    rng: Mutex<Box<dyn RngCore + Send>>,
}

impl FakeGameRepository {
    /// Deterministic clock **and** seeded CSPRNG for tests: repository-
    /// generated game ids and invitation tokens are then reproducible.
    pub fn with_seeded_rng(now: &'static str, seed: u64) -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeState::default())),
            clock: Arc::new(move || now.to_string()),
            rng: Mutex::new(Box::new(StdRng::seed_from_u64(seed))),
        }
    }

    /// A second handle over the **same** in-memory state. For
    /// reconstruction acceptance tests only: the handle shares this
    /// repository's live state, which is explicitly **not** a
    /// process-restart durability claim (P3-M3.2/M3.3) and not evidence
    /// that invitation tokens survive a restart.
    pub fn shared_handle(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            clock: Arc::clone(&self.clock),
            rng: Mutex::new(Box::new(StdRng::from_rng(&mut rand::rng()))),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> String {
        (self.clock)()
    }
}

impl GameRepository for FakeGameRepository {
    async fn create_game(&self, request: CreateGameRequest) -> Result<CreatedGame, RepoError> {
        self.create_game_sync(request)
    }

    async fn load_game(&self, game_id: GameId) -> Result<Option<GameRecord>, RepoError> {
        Ok(self.lock().games.get(&game_id).cloned())
    }

    async fn load_active_games(&self) -> Result<Vec<GameRecord>, RepoError> {
        let mut active: Vec<GameRecord> = self
            .lock()
            .games
            .values()
            .filter(|record| {
                matches!(
                    record.lifecycle_state,
                    LifecycleState::WaitingForPlayers
                        | LifecycleState::Ready
                        | LifecycleState::Active
                )
            })
            .cloned()
            .collect();
        // HashMap iteration order is unstable; sort for deterministic tests.
        active.sort_by_key(|record| record.game_id.0);
        Ok(active)
    }

    async fn commit_transition(&self, transition: Transition) -> Result<CommitResult, RepoError> {
        self.commit_sync(transition)
    }
}

impl FakeGameRepository {
    /// The §8.8 creation transaction as one atomic unit (ADR-0005 rev. 4
    /// §11): idempotency lookup, **repository-generated** `GameId` and
    /// invitation token, digest computation, and the atomic insert of the
    /// game row, the creator seat, and the idempotency record.
    fn create_game_sync(&self, request: CreateGameRequest) -> Result<CreatedGame, RepoError> {
        let CreateGameRequest {
            actor,
            command_id,
            color,
        } = request;
        // The idempotency payload hash is over the CreateGame command
        // (§8.8); reconstruct it from the request.
        let command = Command::CreateGame { color, command_id };
        let payload_hash = conv::payload_hash(&command).ok_or_else(|| {
            RepoError::Persistence("create-game payload hash unavailable".to_string())
        })?;
        let mut state = self.lock();
        // §11 semantic replay: same key, same payload ⇒ the **original**
        // game identity and the **original** token value (the plaintext
        // lives only in this instance's `create_requests` row — the
        // P3-M2 ack-cache precedent).
        if let Some(stored) = state.create_requests.get(&(actor, command_id)).cloned() {
            if stored.payload_hash != payload_hash {
                return Err(RepoError::Rejected(err::duplicate_command(
                    "conflicting_payload",
                )));
            }
            let record = state.games.get(&stored.game_id).cloned().ok_or_else(|| {
                RepoError::Persistence("create_requests row references a missing game".to_string())
            })?;
            return Ok(CreatedGame {
                record,
                invitation_token: stored.invitation_token,
            });
        }
        // §11: the repository generates the identity and the token
        // **inside** the creation transaction. Lock order is fixed:
        // state first, rng second — nothing locks the rng first.
        let issued = {
            let mut rng = self.rng.lock().unwrap_or_else(PoisonError::into_inner);
            tokens::generate(&mut *rng)
        };
        let token = InvitationToken::new(issued.wire);
        let game_id = GameId(Uuid::new_v4());
        let now = self.now();
        let record = GameRecord {
            game_id,
            version: GameVersion(0),
            lifecycle_state: LifecycleState::WaitingForPlayers,
            initial_fen: ChessGame::new().to_fen(),
            seats: vec![PlayerSeat {
                player_id: actor,
                color,
            }],
            result: None,
            result_reason: None,
            created_at: now.clone(),
            updated_at: now,
            finished_at: None,
            archived_at: None,
            // §7.3a/§9.6: the stored record carries the digest only.
            invitation_token_hash: issued.digest,
            invitation_token_encrypted: None,
            pending_draw_offer: None,
            moves: Vec::new(),
        };
        state.create_requests.insert(
            (actor, command_id),
            StoredCreateRequest {
                payload_hash,
                game_id,
                invitation_token: token.clone(),
            },
        );
        state.games.insert(game_id, record.clone());
        Ok(CreatedGame {
            record,
            invitation_token: token,
        })
    }

    /// The §8.2 transaction in full as one atomic unit.
    fn commit_sync(&self, transition: Transition) -> Result<CommitResult, RepoError> {
        let Transition {
            actor,
            command,
            payload_hash,
        } = transition;
        let (game_id, command_id) =
            ids_of(&command).ok_or_else(|| RepoError::Rejected(err::internal()))?;
        // D-10 fail-closed: the repository re-derives the canonical digest
        // and rejects a caller-supplied mismatch as a persistence-class
        // failure (never silently trusts it).
        let derived = conv::payload_hash(&command)
            .ok_or_else(|| RepoError::Persistence("payload hash unavailable".to_string()))?;
        if derived != payload_hash {
            return Err(RepoError::Persistence(
                "caller payload hash mismatch".to_string(),
            ));
        }
        // One mutex substitutes for BEGIN + the §8.2 step-4 row lock; the
        // post-lock idempotency lookup below therefore also covers the
        // pre-lock step 1 (the fake has no window between the two).
        let mut state = self.lock();
        let key = (game_id, actor, command_id);
        if let Some(stored) = state.commands.get(&key).cloned() {
            if stored.payload_hash != payload_hash {
                return Err(RepoError::Rejected(err::duplicate_command(
                    "conflicting_payload",
                )));
            }
            return Ok(CommitResult::Replayed { ack: stored.ack });
        }
        let Some(mut record) = state.games.get(&game_id).cloned() else {
            return Err(RepoError::Rejected(err::game_not_found()));
        };
        let now = self.now();
        let ack = apply(&mut record, actor, &command, &now)?;
        // D-6 defensive invariant: the ack's version always equals the
        // persisted resulting_version.
        if ack_version(&ack) != record.version {
            return Err(RepoError::Persistence(
                "ack version does not equal resulting version".to_string(),
            ));
        }
        state.commands.insert(
            key,
            StoredCommand {
                payload_hash,
                ack: ack.clone(),
                resulting_version: record.version,
            },
        );
        state.games.insert(game_id, record);
        Ok(CommitResult::Committed {
            version: ack_version(&ack),
            ack,
        })
    }
}

/// Steps 4–8 of §8.2 against the locked record, mirroring
/// [GameRegistry](crate::GameRegistry)::apply_mutating exactly: the
/// same ordering, the same subcodes, the same accepted-no-op semantics.
fn apply(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<CommandAck, RepoError> {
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
) -> Result<CommandAck, RepoError> {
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
    Ok(CommandAck::CommandAccepted {
        command_id: *command_id,
        version: record.version,
    })
}

/// §5.5 RespondDrawOffer — gated on a pending offer whose offerer is the
/// *opponent*; no seat-membership or lifecycle prelude.
fn apply_respond_draw_offer(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<CommandAck, RepoError> {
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
    Ok(CommandAck::CommandAccepted {
        command_id: *command_id,
        version: record.version,
    })
}

/// §5.5 CancelDrawOffer — the offerer withdraws their own pending offer.
fn apply_cancel_draw_offer(
    record: &mut GameRecord,
    actor: PlayerId,
    command: &Command,
    now: &str,
) -> Result<CommandAck, RepoError> {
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
    Ok(CommandAck::CommandAccepted {
        command_id: *command_id,
        version: record.version,
    })
}

/// Steps 6–8 for the seat-holding commands — mirrors the registry's
/// apply_seated arm for arm.
fn apply_seated(
    record: &mut GameRecord,
    actor: PlayerId,
    color: Color,
    command: &Command,
    now: &str,
) -> Result<CommandAck, RepoError> {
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
            Ok(CommandAck::CommandAccepted {
                command_id: *command_id,
                version: record.version,
            })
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
            Ok(CommandAck::MoveAccepted(acceptance))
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
                    Ok(CommandAck::DrawClaimResult {
                        command_id: *command_id,
                        version: record.version,
                        granted: true,
                        reason: draw_reason(rule_core).to_string(),
                    })
                }
                // §5.6: a failed or inadmissible claim is a processed
                // command with a negative evaluation — recorded and
                // acked, but no transition, no version bump (D-6: the
                // recorded resulting_version is the unchanged version).
                DrawClaimEvaluation::FailedCurrentPosition { .. }
                | DrawClaimEvaluation::Inadmissible { .. } => Ok(CommandAck::DrawClaimResult {
                    command_id: *command_id,
                    version: record.version,
                    granted: false,
                    reason: "not_claimable".to_string(),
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
            Ok(CommandAck::CommandAccepted {
                command_id: *command_id,
                version: record.version,
            })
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
            Ok(CommandAck::CommandAccepted {
                command_id: *command_id,
                version: record.version,
            })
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
            Ok(CommandAck::CommandAccepted {
                command_id: *command_id,
                version: record.version,
            })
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
fn set_pending_offer(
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
fn reconstruct(record: &GameRecord) -> Result<ChessGame, RepoError> {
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

/// The version an ack reports (§4.4: every ack carries it).
fn ack_version(ack: &CommandAck) -> GameVersion {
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
fn ids_of(command: &Command) -> Option<(GameId, CommandId)> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use chess_models::DrawRule;
    use futures::executor::block_on;

    const NOW: &str = "2026-01-01T00:00:00Z";

    fn repo() -> FakeGameRepository {
        // Deterministic clock **and** seeded RNG: repository-generated
        // game ids and invitation tokens are reproducible.
        FakeGameRepository::with_seeded_rng(NOW, 7)
    }

    fn player(n: u128) -> PlayerId {
        PlayerId(Uuid::from_u128(n))
    }

    fn command_id(n: u128) -> CommandId {
        CommandId(Uuid::from_u128(n))
    }

    fn create(
        repo: &FakeGameRepository,
        actor: PlayerId,
        cmd: CommandId,
        color: Color,
    ) -> Result<CreatedGame, RepoError> {
        block_on(repo.create_game(CreateGameRequest {
            actor,
            command_id: cmd,
            color,
        }))
    }

    fn commit_hashed(
        repo: &FakeGameRepository,
        actor: PlayerId,
        command: Command,
        payload_hash: [u8; 32],
    ) -> Result<CommitResult, RepoError> {
        block_on(repo.commit_transition(Transition {
            actor,
            command,
            payload_hash,
        }))
    }

    fn commit(
        repo: &FakeGameRepository,
        actor: PlayerId,
        command: Command,
    ) -> Result<CommitResult, RepoError> {
        let payload_hash = conv::payload_hash(&command).expect("mutating command hashes");
        commit_hashed(repo, actor, command, payload_hash)
    }

    fn load(repo: &FakeGameRepository, game_id: GameId) -> GameRecord {
        block_on(repo.load_game(game_id))
            .unwrap()
            .expect("game exists")
    }

    fn move_command(game_id: GameId, cmd: u128, expected: u64, uci: &str) -> Command {
        Command::MakeMove {
            game_id,
            command_id: command_id(cmd),
            expected_version: GameVersion(expected),
            uci: uci.to_string(),
        }
    }

    /// The standard fixture: creator White (v0), joiner Black (v1),
    /// started (v2, `Active`). The invitation token comes from the
    /// repository-generated [CreatedGame] result (§11).
    fn active_game() -> (FakeGameRepository, GameId, InvitationToken) {
        let repo = repo();
        let created = create(&repo, player(1), command_id(1), Color::White).unwrap();
        let game_id = created.record.game_id;
        commit(
            &repo,
            player(2),
            Command::JoinGame {
                game_id,
                invitation_token: created.invitation_token.clone(),
                command_id: command_id(2),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id,
                command_id: command_id(3),
                expected_version: GameVersion(1),
            },
        )
        .unwrap();
        (repo, game_id, created.invitation_token)
    }

    #[test]
    fn create_game_generates_identity_token_and_stores_digest_only() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(1), Color::White).unwrap();
        let record = created.record;
        // Criterion 1: the repository generates the GameId and the
        // invitation token — the caller supplied neither.
        assert_ne!(record.game_id, GameId(Uuid::from_u128(0)));
        let wire = created.invitation_token.as_str();
        assert_eq!(wire.len(), 43);
        let raw = tokens::parse_wire(wire).expect("generated token must parse");
        assert_eq!(record.version, GameVersion(0));
        assert_eq!(record.lifecycle_state, LifecycleState::WaitingForPlayers);
        assert_eq!(record.initial_fen, ChessGame::new().to_fen());
        assert_eq!(
            record.seats,
            vec![PlayerSeat {
                player_id: player(1),
                color: Color::White,
            }]
        );
        // §7.3a/§9.6: the stored record carries the digest of the
        // repository-generated token — never the plaintext.
        assert_eq!(record.invitation_token_hash, tokens::digest_of(&raw));
        assert_eq!(record.invitation_token_encrypted, None);
        assert_eq!(record.result, None);
        assert_eq!(record.result_reason, None);
        assert_eq!(record.finished_at, None);
        assert_eq!(record.archived_at, None);
        assert_eq!(record.pending_draw_offer, None);
        assert!(record.moves.is_empty());
        assert_eq!(record.created_at, NOW);
        assert_eq!(record.updated_at, NOW);
        assert!(!format!("{record:?}").contains(wire));
        assert_eq!(load(&repo, record.game_id), record);
    }

    #[test]
    fn create_game_is_idempotent_per_actor_and_command() {
        let repo = repo();
        let first = create(&repo, player(1), command_id(5), Color::White).unwrap();
        // Criterion 2 (§11 semantic replay): same key, same payload ⇒
        // the original game identity **and the original token value**.
        let replay = create(&repo, player(1), command_id(5), Color::White).unwrap();
        assert_eq!(first, replay);
        // The idempotency key is (actor, command_id): a different actor
        // with the same command id creates a different game (§8.8), with
        // its own repository-generated identity and token.
        let other = create(&repo, player(9), command_id(5), Color::White).unwrap();
        assert_ne!(other.record.game_id, first.record.game_id);
        assert_ne!(other.invitation_token, first.invitation_token);
        assert_ne!(
            other.record.invitation_token_hash,
            first.record.invitation_token_hash
        );
    }

    #[test]
    fn create_game_conflicting_payload_is_rejected() {
        let repo = repo();
        create(&repo, player(1), command_id(6), Color::White).unwrap();
        // Criterion 3: same key, different payload ⇒ DUPLICATE_COMMAND.
        let rejection = create(&repo, player(1), command_id(6), Color::Black).unwrap_err();
        assert_eq!(
            rejection,
            RepoError::Rejected(err::duplicate_command("conflicting_payload"))
        );
    }

    #[test]
    fn plaintext_token_never_reaches_stored_representations() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(1), Color::White).unwrap();
        let wire = created.invitation_token.as_str().to_string();
        let game_id = created.record.game_id;
        // Criterion 4: the plaintext exists only in the transient
        // CreatedGame result — not in the record, not in the stored
        // command rows, not in the idempotency row, not in any Debug
        // (logging) rendering.
        assert!(!format!("{:?}", created.record).contains(&wire));
        assert!(!format!("{:?}", created).contains(&wire));
        // Advance the game so stored command rows exist, then scan
        // every stored representation.
        commit(
            &repo,
            player(2),
            Command::JoinGame {
                game_id,
                invitation_token: created.invitation_token.clone(),
                command_id: command_id(2),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id,
                command_id: command_id(3),
                expected_version: GameVersion(1),
            },
        )
        .unwrap();
        commit(&repo, player(1), move_command(game_id, 4, 2, "e2e4")).unwrap();
        let state = repo.lock();
        for (key, stored) in &state.commands {
            assert!(!format!("{stored:?}").contains(&wire), "leak via {key:?}");
            assert!(
                !matches!(stored.ack, CommandAck::GameCreated { .. }),
                "GameCreated acks are never stored (§7.3b)"
            );
        }
        for (key, stored) in &state.create_requests {
            assert!(!format!("{stored:?}").contains(&wire), "leak via {key:?}");
        }
    }

    #[test]
    fn commit_requires_an_existing_game() {
        let repo = repo();
        let error = commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id: GameId(Uuid::from_u128(42)),
                command_id: command_id(1),
                expected_version: GameVersion(0),
            },
        )
        .unwrap_err();
        assert_eq!(error, RepoError::Rejected(err::game_not_found()));
    }

    #[test]
    fn commit_rejects_nonmutating_and_creation_commands() {
        let repo = repo();
        let record = create(&repo, player(1), command_id(1), Color::White)
            .unwrap()
            .record;
        // Ping/RequestSync/CreateGame never reach commit_transition
        // (§7.2); reaching it with them is a contract violation, so the
        // fake rejects with INTERNAL_ERROR before any state is touched.
        for command in [
            Command::Ping,
            Command::RequestSync {
                game_id: record.game_id,
                since_version: GameVersion(0),
            },
            Command::CreateGame {
                color: Color::Black,
                command_id: command_id(2),
            },
        ] {
            let error = commit_hashed(&repo, player(1), command, [0u8; 32]).unwrap_err();
            assert_eq!(error, RepoError::Rejected(err::internal()));
        }
        assert_eq!(load(&repo, record.game_id).version, GameVersion(0));
    }

    #[test]
    fn commit_fails_closed_on_payload_hash_mismatch() {
        let (repo, game_id, _) = active_game();
        let command = move_command(game_id, 10, 2, "e2e4");
        let error = commit_hashed(&repo, player(1), command, [0u8; 32]).unwrap_err();
        assert!(matches!(error, RepoError::Persistence(_)));
        // Nothing was recorded: the game is untouched and the real
        // command still commits afterwards.
        assert_eq!(load(&repo, game_id).version, GameVersion(2));
        commit(&repo, player(1), move_command(game_id, 10, 2, "e2e4")).unwrap();
        assert_eq!(load(&repo, game_id).version, GameVersion(3));
    }

    #[test]
    fn move_commit_updates_the_record_and_moves_rows() {
        let (repo, game_id, _) = active_game();
        let result = commit(&repo, player(1), move_command(game_id, 10, 2, "e2e4")).unwrap();
        let CommitResult::Committed { version, ack } = result else {
            panic!("expected a committed transition");
        };
        assert_eq!(version, GameVersion(3));
        match ack {
            CommandAck::MoveAccepted(acceptance) => {
                assert_eq!(acceptance.command_id, command_id(10));
                assert_eq!(acceptance.version, GameVersion(3));
                assert_eq!(acceptance.uci, "e2e4");
                assert_eq!(acceptance.san, "e4");
                let mut chess = ChessGame::new();
                chess
                    .apply_move(ChessMove::parse_uci("e2e4").unwrap())
                    .unwrap();
                assert_eq!(acceptance.fen, chess.to_fen());
            }
            other => panic!("unexpected ack: {other:?}"),
        }
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(3));
        assert_eq!(record.lifecycle_state, LifecycleState::Active);
        assert_eq!(record.updated_at, NOW);
        assert_eq!(
            record.moves,
            vec![GameMove {
                ply: 1,
                uci: "e2e4".to_string(),
                san: Some("e4".to_string()),
                created_at: NOW.to_string(),
            }]
        );
    }

    #[test]
    fn identical_command_replays_the_stored_ack_without_state_change() {
        let (repo, game_id, _) = active_game();
        let command = move_command(game_id, 11, 2, "d2d4");
        let first = commit(&repo, player(1), command.clone()).unwrap();
        // The replay carries the now-stale expected_version: the
        // idempotency lookup precedes the version check (§8.2 steps
        // 3/5), exactly as in the registry.
        let replay = commit(&repo, player(1), command).unwrap();
        match (&first, &replay) {
            (CommitResult::Committed { ack, .. }, CommitResult::Replayed { ack: replayed }) => {
                assert_eq!(ack, replayed)
            }
            _ => panic!("expected commit then replay"),
        }
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(3));
        assert_eq!(record.moves.len(), 1);
        assert_eq!(record.updated_at, NOW);
    }

    #[test]
    fn conflicting_payload_under_one_command_id_is_rejected() {
        let (repo, game_id, _) = active_game();
        commit(&repo, player(1), move_command(game_id, 12, 2, "e2e4")).unwrap();
        let error = commit(&repo, player(1), move_command(game_id, 12, 2, "d2d4")).unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::duplicate_command("conflicting_payload"))
        );
        assert_eq!(load(&repo, game_id).version, GameVersion(3));
    }

    #[test]
    fn stale_version_is_rejected() {
        let (repo, game_id, _) = active_game();
        let error = commit(&repo, player(1), move_command(game_id, 13, 1, "e2e4")).unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::stale_version(GameVersion(2)))
        );
        assert_eq!(load(&repo, game_id).version, GameVersion(2));
    }

    #[test]
    fn unseated_actor_is_not_authorized() {
        let (repo, game_id, _) = active_game();
        let error = commit(&repo, player(3), move_command(game_id, 14, 2, "e2e4")).unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::not_authorized("not_seated"))
        );
        assert_eq!(load(&repo, game_id).version, GameVersion(2));
    }

    #[test]
    fn out_of_turn_is_rejected_before_the_version_check() {
        let (repo, game_id, _) = active_game();
        // Black moves first: the turn check (§8.2 step 9) precedes
        // expected_version, so a correct expected_version still fails.
        let error = commit(&repo, player(2), move_command(game_id, 15, 2, "e7e5")).unwrap_err();
        assert_eq!(error, RepoError::Rejected(err::not_your_turn()));
    }

    #[test]
    fn malformed_and_illegal_moves_are_rejected() {
        let (repo, game_id, _) = active_game();
        let malformed = commit(&repo, player(1), move_command(game_id, 16, 2, "e2")).unwrap_err();
        assert_eq!(
            malformed,
            RepoError::Rejected(err::illegal_move("malformed_uci"))
        );
        // Syntactically valid, but the king cannot leap to e3.
        let illegal = commit(&repo, player(1), move_command(game_id, 17, 2, "e1e3")).unwrap_err();
        assert_eq!(
            illegal,
            RepoError::Rejected(err::illegal_move("not_a_legal_move"))
        );
        assert_eq!(load(&repo, game_id).version, GameVersion(2));
    }

    #[test]
    fn start_game_requires_ready_and_cannot_repeat() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(20), Color::White).unwrap();
        let record = created.record;
        let game_id = record.game_id;
        // WaitingForPlayers: StartGame is not_started.
        let error = commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id,
                command_id: command_id(21),
                expected_version: GameVersion(0),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::game_not_active(Some("not_started")))
        );
        // A wrong token fails indistinguishably (§9.6) and records
        // nothing.
        let other = create(&repo, player(8), command_id(26), Color::Black).unwrap();
        let error = commit(
            &repo,
            player(2),
            Command::JoinGame {
                game_id,
                invitation_token: other.invitation_token,
                command_id: command_id(22),
                expected_version: GameVersion(0),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::not_authorized("invalid_invitation"))
        );
        // Join with the real token, then start: Ready ⇒ Active at v2.
        commit(
            &repo,
            player(2),
            Command::JoinGame {
                game_id,
                invitation_token: created.invitation_token.clone(),
                command_id: command_id(23),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id,
                command_id: command_id(24),
                expected_version: GameVersion(1),
            },
        )
        .unwrap();
        assert_eq!(load(&repo, game_id).lifecycle_state, LifecycleState::Active);
        // Active: StartGame was already issued.
        let error = commit(
            &repo,
            player(1),
            Command::StartGame {
                game_id,
                command_id: command_id(25),
                expected_version: GameVersion(2),
            },
        )
        .unwrap_err();
        assert_eq!(error, RepoError::Rejected(err::game_not_active(None)));
    }

    #[test]
    fn join_flow_seats_the_second_player_and_advances_to_ready() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(30), Color::White).unwrap();
        let record = created.record;
        let token = created.invitation_token;
        let game_id = record.game_id;
        let result = commit(
            &repo,
            player(2),
            Command::JoinGame {
                game_id,
                invitation_token: token.clone(),
                command_id: command_id(31),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        match result {
            CommitResult::Committed { version, ack } => {
                assert_eq!(version, GameVersion(1));
                assert_eq!(
                    ack,
                    CommandAck::CommandAccepted {
                        command_id: command_id(31),
                        version: GameVersion(1),
                    }
                );
            }
            CommitResult::Replayed { .. } => panic!("expected a commit"),
        }
        let record = load(&repo, game_id);
        assert_eq!(record.lifecycle_state, LifecycleState::Ready);
        assert_eq!(
            record.seats,
            vec![
                PlayerSeat {
                    player_id: player(1),
                    color: Color::White,
                },
                PlayerSeat {
                    player_id: player(2),
                    color: Color::Black,
                },
            ]
        );
    }

    #[test]
    fn join_token_failures_are_indistinguishable() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(31), Color::White).unwrap();
        let record = created.record;
        let token = created.invitation_token;
        let game_id = record.game_id;
        let join = |actor: PlayerId,
                    cmd: CommandId,
                    invitation_token: InvitationToken,
                    expected: GameVersion| {
            commit(
                &repo,
                actor,
                Command::JoinGame {
                    game_id,
                    invitation_token,
                    command_id: cmd,
                    expected_version: expected,
                },
            )
        };
        let invalid = RepoError::Rejected(err::not_authorized("invalid_invitation"));
        // Malformed wire form.
        assert_eq!(
            join(
                player(2),
                command_id(32),
                InvitationToken::new("!!!"),
                GameVersion(0)
            )
            .unwrap_err(),
            invalid
        );
        // A valid token issued for another game.
        let other_token = create(&repo, player(8), command_id(33), Color::Black)
            .unwrap()
            .invitation_token;
        assert_eq!(
            join(player(2), command_id(34), other_token, GameVersion(0)).unwrap_err(),
            invalid
        );
        // Stale version with the real token: a separate, distinguishable
        // error while the game is still WaitingForPlayers.
        assert_eq!(
            join(player(2), command_id(35), token.clone(), GameVersion(5)).unwrap_err(),
            RepoError::Rejected(err::stale_version(GameVersion(0)))
        );
        // Consumed: past WaitingForPlayers the token no longer works,
        // even though it is the right token for this game.
        join(player(2), command_id(36), token.clone(), GameVersion(0)).unwrap();
        assert_eq!(
            join(player(3), command_id(37), token, GameVersion(1)).unwrap_err(),
            invalid
        );
    }

    #[test]
    fn rejoin_by_a_seated_player_is_seat_taken() {
        let repo = repo();
        let created = create(&repo, player(1), command_id(38), Color::White).unwrap();
        let record = created.record;
        let token = created.invitation_token;
        let game_id = record.game_id;
        let error = commit(
            &repo,
            player(1),
            Command::JoinGame {
                game_id,
                invitation_token: token,
                command_id: command_id(39),
                expected_version: GameVersion(0),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::seat_taken("same_player_both_seats"))
        );
    }

    #[test]
    fn cancel_game_flow_ends_the_game_as_cancelled() {
        let repo = repo();
        let record = create(&repo, player(1), command_id(40), Color::White)
            .unwrap()
            .record;
        let game_id = record.game_id;
        let result = commit(
            &repo,
            player(1),
            Command::CancelGame {
                game_id,
                command_id: command_id(41),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        assert!(matches!(result, CommitResult::Committed { .. }));
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(1));
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::Cancelled));
        assert_eq!(record.finished_at, Some(NOW.to_string()));
        // §14A D-1: post-cancellation commands use already_finished.
        let error = commit(
            &repo,
            player(1),
            Command::CancelGame {
                game_id,
                command_id: command_id(42),
                expected_version: GameVersion(1),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::game_not_active(Some("already_finished")))
        );
    }

    #[test]
    fn cancel_game_is_rejected_once_active() {
        let (repo, game_id, _) = active_game();
        let error = commit(
            &repo,
            player(1),
            Command::CancelGame {
                game_id,
                command_id: command_id(43),
                expected_version: GameVersion(2),
            },
        )
        .unwrap_err();
        assert_eq!(error, RepoError::Rejected(err::game_not_active(None)));
    }

    #[test]
    fn resign_gives_the_opponent_the_win() {
        let (repo, game_id, _) = active_game();
        let result = commit(
            &repo,
            player(1),
            Command::Resign {
                game_id,
                command_id: command_id(44),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        assert!(matches!(result, CommitResult::Committed { .. }));
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(3));
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::BlackWin));
        assert_eq!(record.finished_at, Some(NOW.to_string()));
        // Post-finish rejection (§5.1, §14A D-1).
        let error = commit(&repo, player(2), move_command(game_id, 45, 3, "e7e5")).unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::game_not_active(Some("already_finished")))
        );
    }

    #[test]
    fn terminal_move_finishes_the_game_with_the_result() {
        let (repo, game_id, _) = active_game();
        // Fool's mate: 1.f3 e5 2.g4 Qh4# — Black delivers mate.
        let sequence = [
            (player(1), "f2f3", 2u64),
            (player(2), "e7e5", 3),
            (player(1), "g2g4", 4),
            (player(2), "d8h4", 5),
        ];
        for (index, (actor, uci, expected)) in sequence.into_iter().enumerate() {
            commit(
                &repo,
                actor,
                move_command(game_id, 50 + index as u128, expected, uci),
            )
            .unwrap();
        }
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(6));
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        // Fool's mate is delivered by Black: Black wins.
        assert_eq!(record.result, Some(GameResult::BlackWin));
        assert_eq!(record.finished_at, Some(NOW.to_string()));
        assert_eq!(record.moves.len(), 4);
        assert_eq!(
            record
                .moves
                .iter()
                .map(|row| row.uci.as_str())
                .collect::<Vec<_>>(),
            vec!["f2f3", "e7e5", "g2g4", "d8h4"]
        );
        assert_eq!(
            record.moves.iter().map(|row| row.ply).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        // The final ack reports the terminal version.
        let replay = commit(&repo, player(2), move_command(game_id, 53, 5, "d8h4")).unwrap();
        match replay {
            CommitResult::Replayed { ack } => match ack {
                CommandAck::MoveAccepted(acceptance) => {
                    assert_eq!(acceptance.version, GameVersion(6));
                    assert_eq!(acceptance.uci, "d8h4");
                }
                other => panic!("unexpected ack: {other:?}"),
            },
            CommitResult::Committed { .. } => panic!("expected a replay"),
        }
    }

    #[test]
    fn load_game_returns_none_for_unknown_ids() {
        let repo = repo();
        assert_eq!(
            block_on(repo.load_game(GameId(Uuid::from_u128(999)))).unwrap(),
            None
        );
    }

    #[test]
    fn load_active_games_excludes_finished_games() {
        let repo = repo();
        let waiting = create(&repo, player(1), command_id(60), Color::White).unwrap();
        // A second game, joined and started (Active).
        let active = create(&repo, player(2), command_id(61), Color::Black).unwrap();
        let active_game_id = active.record.game_id;
        let active_token = active.invitation_token.clone();
        commit(
            &repo,
            player(1),
            Command::JoinGame {
                game_id: active_game_id,
                invitation_token: active_token,
                command_id: command_id(62),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        commit(
            &repo,
            player(2),
            Command::StartGame {
                game_id: active_game_id,
                command_id: command_id(63),
                expected_version: GameVersion(1),
            },
        )
        .unwrap();
        // A third game, cancelled (Finished).
        let cancelled = create(&repo, player(3), command_id(64), Color::White).unwrap();
        let cancelled_game_id = cancelled.record.game_id;
        commit(
            &repo,
            player(3),
            Command::CancelGame {
                game_id: cancelled_game_id,
                command_id: command_id(65),
                expected_version: GameVersion(0),
            },
        )
        .unwrap();
        let active_records = block_on(repo.load_active_games()).unwrap();
        let ids: Vec<GameId> = active_records.iter().map(|record| record.game_id).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&waiting.record.game_id));
        assert!(ids.contains(&active_game_id));
        // Deterministic order: sorted by game id.
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted);
        // The finished game is still retrievable via load_game.
        let record = load(&repo, cancelled_game_id);
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
    }

    /// The §5.6 threefold sequence: two full knight cycles return the
    /// initial position for the third time (plies 0, 4, 8).
    const KNIGHT_CYCLE: [&str; 4] = ["g1f3", "g8f6", "f3g1", "f6g8"];

    #[test]
    fn threefold_claim_is_granted_and_finishes_the_game() {
        let (repo, game_id, _) = active_game();
        for (index, uci) in KNIGHT_CYCLE.iter().chain(KNIGHT_CYCLE.iter()).enumerate() {
            let actor = if index % 2 == 0 { player(1) } else { player(2) };
            commit(
                &repo,
                actor,
                move_command(game_id, 70 + index as u128, 2 + index as u64, uci),
            )
            .unwrap();
        }
        assert_eq!(load(&repo, game_id).version, GameVersion(10));
        let result = commit(
            &repo,
            player(1),
            Command::ClaimDraw {
                game_id,
                command_id: command_id(78),
                expected_version: GameVersion(10),
                rule: DrawRule::ThreefoldRepetition,
            },
        )
        .unwrap();
        let CommitResult::Committed { version, ack } = result else {
            panic!("expected a committed transition");
        };
        assert_eq!(version, GameVersion(11));
        assert_eq!(
            ack,
            CommandAck::DrawClaimResult {
                command_id: command_id(78),
                version: GameVersion(11),
                granted: true,
                reason: "threefold_repetition".to_string(),
            }
        );
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(11));
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::Draw));
        assert_eq!(record.finished_at, Some(NOW.to_string()));
        assert_eq!(record.moves.len(), 8);
    }

    #[test]
    fn failed_draw_claim_is_an_accepted_noop_without_version_bump() {
        let (repo, game_id, _) = active_game();
        // The initial position has occurred once: not claimable (§5.6).
        let claim = || Command::ClaimDraw {
            game_id,
            command_id: command_id(80),
            expected_version: GameVersion(2),
            rule: DrawRule::ThreefoldRepetition,
        };
        let result = commit(&repo, player(1), claim()).unwrap();
        let CommitResult::Committed { version, ack } = result else {
            panic!("expected a committed transition");
        };
        assert_eq!(version, GameVersion(2));
        assert_eq!(
            ack,
            CommandAck::DrawClaimResult {
                command_id: command_id(80),
                version: GameVersion(2),
                granted: false,
                reason: "not_claimable".to_string(),
            }
        );
        // D-6: the recorded ack reports the *unchanged* version, and the
        // record itself did not move.
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(2));
        assert_eq!(record.lifecycle_state, LifecycleState::Active);
        assert!(record.moves.is_empty());
        // The no-op is recorded and replayable like any command.
        let replay = commit(&repo, player(1), claim()).unwrap();
        match (&ack, &replay) {
            (original, CommitResult::Replayed { ack: replayed }) => assert_eq!(original, replayed),
            _ => panic!("expected a replay"),
        }
    }

    #[test]
    fn draw_offer_full_cycle() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(90),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        // One pending offer at a time (§5.5), checked before the version.
        let error = commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(91),
                expected_version: GameVersion(3),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::draw_offer_not_pending("offer_already_pending"))
        );
        // §12: the offer is durable record state — offerer player(1),
        // created at the version immediately before the bump (v2).
        assert_eq!(
            load(&repo, game_id).pending_draw_offer,
            Some(PendingDrawOffer {
                offerer_player_id: player(1),
                created_at_version: GameVersion(2),
            })
        );
        // Only the opponent may respond.
        let error = commit(
            &repo,
            player(1),
            Command::RespondDrawOffer {
                game_id,
                command_id: command_id(92),
                expected_version: GameVersion(3),
                accept: true,
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::draw_offer_not_pending("not_opponent"))
        );
        // A rejection clears the offer and bumps the version.
        commit(
            &repo,
            player(2),
            Command::RespondDrawOffer {
                game_id,
                command_id: command_id(93),
                expected_version: GameVersion(3),
                accept: false,
            },
        )
        .unwrap();
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(4));
        assert_eq!(record.lifecycle_state, LifecycleState::Active);
        // The rejection cleared the offer in the same transaction.
        assert_eq!(record.pending_draw_offer, None);
        // Re-offer, then accept: Finished/Draw at v6.
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(94),
                expected_version: GameVersion(4),
            },
        )
        .unwrap();
        assert_eq!(
            load(&repo, game_id).pending_draw_offer,
            Some(PendingDrawOffer {
                offerer_player_id: player(1),
                created_at_version: GameVersion(4),
            })
        );
        commit(
            &repo,
            player(2),
            Command::RespondDrawOffer {
                game_id,
                command_id: command_id(95),
                expected_version: GameVersion(5),
                accept: true,
            },
        )
        .unwrap();
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(6));
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::Draw));
        assert_eq!(record.finished_at, Some(NOW.to_string()));
        // The accepted response cleared the offer too.
        assert_eq!(record.pending_draw_offer, None);
    }

    #[test]
    fn an_accepted_move_clears_the_pending_offer() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(96),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        // §5.5: an offer does not block play — any accepted move clears
        // the pending offer (here: the offerer's own next move).
        commit(&repo, player(1), move_command(game_id, 97, 3, "e2e4")).unwrap();
        assert_eq!(load(&repo, game_id).pending_draw_offer, None);
        // Responding after the clearing move fails.
        let error = commit(
            &repo,
            player(2),
            Command::RespondDrawOffer {
                game_id,
                command_id: command_id(98),
                expected_version: GameVersion(4),
                accept: true,
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::draw_offer_not_pending("no_pending_offer"))
        );
    }

    #[test]
    fn cancel_draw_offer_flow() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(99),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        // Only the offerer may cancel their own offer.
        let error = commit(
            &repo,
            player(2),
            Command::CancelDrawOffer {
                game_id,
                command_id: command_id(100),
                expected_version: GameVersion(3),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::draw_offer_not_pending("not_opponent"))
        );
        commit(
            &repo,
            player(1),
            Command::CancelDrawOffer {
                game_id,
                command_id: command_id(101),
                expected_version: GameVersion(3),
            },
        )
        .unwrap();
        assert_eq!(load(&repo, game_id).version, GameVersion(4));
        // The withdrawal cleared the offer in the same transaction.
        assert_eq!(load(&repo, game_id).pending_draw_offer, None);
        // Nothing left to cancel.
        let error = commit(
            &repo,
            player(1),
            Command::CancelDrawOffer {
                game_id,
                command_id: command_id(102),
                expected_version: GameVersion(4),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::draw_offer_not_pending("no_pending_offer"))
        );
    }

    #[test]
    fn draw_commands_require_an_active_game() {
        let repo = repo();
        let record = create(&repo, player(1), command_id(103), Color::White)
            .unwrap()
            .record;
        let game_id = record.game_id;
        let error = commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(104),
                expected_version: GameVersion(0),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::game_not_active(Some("not_started")))
        );
    }

    #[test]
    fn stored_command_records_the_resulting_version() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::ClaimDraw {
                game_id,
                command_id: command_id(110),
                expected_version: GameVersion(2),
                rule: DrawRule::ThreefoldRepetition,
            },
        )
        .unwrap();
        commit(&repo, player(1), move_command(game_id, 111, 2, "e2e4")).unwrap();
        // D-6/§7.3b: every stored command record carries the version its
        // ack reports — the *unchanged* version for an accepted no-op,
        // the post-transition version otherwise.
        let state = repo.lock();
        let noop = state
            .commands
            .get(&(game_id, player(1), command_id(110)))
            .expect("no-op command recorded");
        assert_eq!(noop.resulting_version, GameVersion(2));
        assert_eq!(noop.resulting_version, ack_version(&noop.ack));
        let move_row = state
            .commands
            .get(&(game_id, player(1), command_id(111)))
            .expect("move command recorded");
        assert_eq!(move_row.resulting_version, GameVersion(3));
        assert_eq!(move_row.resulting_version, ack_version(&move_row.ack));
    }

    #[test]
    fn pending_draw_offer_is_persisted_and_reconstructed() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(2),
            Command::OfferDraw {
                game_id,
                command_id: command_id(120),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        // Criterion 5: the offer survives load_game — offerer player(2),
        // created at the version immediately before the bump (v2).
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(3));
        assert_eq!(
            record.pending_draw_offer,
            Some(PendingDrawOffer {
                offerer_player_id: player(2),
                created_at_version: GameVersion(2),
            })
        );
        // Criterion 5: load_active_games reconstructs it too.
        let active = block_on(repo.load_active_games()).unwrap();
        let stored = active
            .iter()
            .find(|row| row.game_id == game_id)
            .expect("active game listed");
        assert_eq!(stored.pending_draw_offer, record.pending_draw_offer);
    }

    #[test]
    fn offer_offerer_is_always_seated() {
        let (repo, game_id, _) = active_game();
        // Criterion 6: an unseated actor can never offer a draw — the
        // apply_seated prelude rejects them before any write.
        let error = commit(
            &repo,
            player(9),
            Command::OfferDraw {
                game_id,
                command_id: command_id(121),
                expected_version: GameVersion(2),
            },
        )
        .unwrap_err();
        assert_eq!(
            error,
            RepoError::Rejected(err::not_authorized("not_seated"))
        );
        assert_eq!(load(&repo, game_id).pending_draw_offer, None);
        // The write point enforces the invariant itself — the fake's
        // stand-in for the composite FK the durable adapters carry.
        let mut record = load(&repo, game_id);
        let version = record.version;
        let rejection = set_pending_offer(&mut record, player(9), version).unwrap_err();
        assert_eq!(
            rejection,
            RepoError::Rejected(err::not_authorized("not_seated"))
        );
        assert_eq!(record.pending_draw_offer, None);
    }

    #[test]
    fn pending_offer_set_and_clear_are_atomic_with_version_and_command_record() {
        let (repo, game_id, _) = active_game();
        // Criterion 7: setting the offer bumps the version and records
        // the accepted command in the same transaction.
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(122),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(3));
        assert_eq!(
            record.pending_draw_offer,
            Some(PendingDrawOffer {
                offerer_player_id: player(1),
                created_at_version: GameVersion(2),
            })
        );
        let state = repo.lock();
        let row = state
            .commands
            .get(&(game_id, player(1), command_id(122)))
            .expect("OfferDraw command recorded");
        assert_eq!(row.resulting_version, GameVersion(3));
        assert_eq!(
            row.ack,
            CommandAck::CommandAccepted {
                command_id: command_id(122),
                version: GameVersion(3),
            }
        );
        drop(state);
        // Clearing by withdrawal is atomic the same way.
        commit(
            &repo,
            player(1),
            Command::CancelDrawOffer {
                game_id,
                command_id: command_id(123),
                expected_version: GameVersion(3),
            },
        )
        .unwrap();
        let record = load(&repo, game_id);
        assert_eq!(record.version, GameVersion(4));
        assert_eq!(record.pending_draw_offer, None);
        let state = repo.lock();
        let row = state
            .commands
            .get(&(game_id, player(1), command_id(123)))
            .expect("CancelDrawOffer command recorded");
        assert_eq!(row.resulting_version, GameVersion(4));
    }

    #[test]
    fn granted_draw_claim_clears_the_pending_offer() {
        let (repo, game_id, _) = active_game();
        for (index, uci) in KNIGHT_CYCLE.iter().chain(KNIGHT_CYCLE.iter()).enumerate() {
            let actor = if index % 2 == 0 { player(1) } else { player(2) };
            commit(
                &repo,
                actor,
                move_command(game_id, 130 + index as u128, 2 + index as u64, uci),
            )
            .unwrap();
        }
        assert_eq!(load(&repo, game_id).version, GameVersion(10));
        // A pending offer exists at claim time.
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(138),
                expected_version: GameVersion(10),
            },
        )
        .unwrap();
        assert!(load(&repo, game_id).pending_draw_offer.is_some());
        let result = commit(
            &repo,
            player(1),
            Command::ClaimDraw {
                game_id,
                command_id: command_id(139),
                expected_version: GameVersion(11),
                rule: DrawRule::ThreefoldRepetition,
            },
        )
        .unwrap();
        let CommitResult::Committed { version, ack } = result else {
            panic!("expected a committed transition");
        };
        assert_eq!(version, GameVersion(12));
        assert!(matches!(ack, CommandAck::DrawClaimResult { .. }));
        let record = load(&repo, game_id);
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::Draw));
        // §12: no stale offer survives the terminal transition — the
        // granted ClaimDraw arm clears it in the same transaction.
        assert_eq!(record.pending_draw_offer, None);
    }

    #[test]
    fn resign_clears_the_pending_offer() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(140),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        commit(
            &repo,
            player(1),
            Command::Resign {
                game_id,
                command_id: command_id(141),
                expected_version: GameVersion(3),
            },
        )
        .unwrap();
        let record = load(&repo, game_id);
        assert_eq!(record.lifecycle_state, LifecycleState::Finished);
        assert_eq!(record.result, Some(GameResult::BlackWin));
        // §12: termination by resignation clears the offer too.
        assert_eq!(record.pending_draw_offer, None);
    }

    #[test]
    fn second_handle_over_shared_state_reconstructs_pending_offer() {
        let (repo, game_id, _) = active_game();
        commit(
            &repo,
            player(1),
            Command::OfferDraw {
                game_id,
                command_id: command_id(142),
                expected_version: GameVersion(2),
            },
        )
        .unwrap();
        // Criterion 8: a second handle over the shared in-memory state
        // reconstructs the pending offer through load_game — the fake's
        // stand-in for "recovered from durable storage". This is shared
        // test state, NOT restart durability (P3-M3.2/M3.3 limitation).
        let handle = repo.shared_handle();
        let record = block_on(handle.load_game(game_id))
            .unwrap()
            .expect("game present");
        assert_eq!(
            record.pending_draw_offer,
            Some(PendingDrawOffer {
                offerer_player_id: player(1),
                created_at_version: GameVersion(2),
            })
        );
    }
}
