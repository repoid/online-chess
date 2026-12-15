#![allow(dead_code)]

//! Shared integration-test harness for `game-server` (P3-M2 acceptance).
//!
//! Everything here is transport-independent: the registry is driven through
//! its public `submit` / `handle_frame` / `upgrade` API, publications are
//! captured by a recording [EventPublisher], and authentication uses a local
//! [SessionVerifier] so the tests build with and without the `dev-auth`
//! feature.

use std::sync::{Arc, Mutex};

use chess_models::Color;
use chess_models::{
    Command, CommandId, DrawRule, GameError, GameEventEnvelope, GameId, GameSnapshot, GameVersion,
    InvitationToken, MoveAcceptance, PlayerId,
};
use game_server::security::{
    AuthError, AuthFailureReason, AuthMethod, Credential, SessionVerifier, UpgradeRequest,
    VerifiedPrincipal,
};
use game_server::session::ConnectionSession;
use game_server::{
    CommandAck, EventPublisher, GameRegistry, GameRegistryConfig, Publication, Submission,
};
use rand::rngs::StdRng;
use rand::SeedableRng;
use uuid::Uuid;

/// Fixed clock value (§2: timestamps are plain RFC 3339 strings).
pub const FIXED_TIME: &str = "2026-01-01T00:00:00Z";

/// The version a game sits at after create → join → start (§6.1: 0 → 1 → 2).
pub const AFTER_START_VERSION: u64 = 2;

/// The version a game sits at after create → join (§6.1: 0 → 1); StartGame
/// validates against this value before bumping to [AFTER_START_VERSION].
pub const AFTER_JOIN_VERSION: u64 = 1;

/// The knight-shuffle cycle used for repetition draws: four plies return the
/// position to the start, so the cycle repeated 2× makes threefold
/// claimable and 4× triggers the automatic fivefold draw.
pub const SHUFFLE_CYCLE: [&str; 4] = ["b1c3", "b8c6", "c3b1", "c6b8"];

/// Fool's mate: Black mates on the fourth ply (§4.4 terminal delivery).
pub const FOOLS_MATE: [&str; 4] = ["f2f3", "e7e5", "g2g4", "d8h4"];

// ---------------------------------------------------------------------------
// Deterministic ids
// ---------------------------------------------------------------------------

pub fn player(seed: u128) -> PlayerId {
    PlayerId(Uuid::from_u128(seed))
}

pub fn command_id(seed: u128) -> CommandId {
    CommandId(Uuid::from_u128(seed))
}

pub fn game_id(seed: u128) -> GameId {
    GameId(Uuid::from_u128(seed))
}

// ---------------------------------------------------------------------------
// Test session verifier (ADR-0009 seam; feature-independent)
// ---------------------------------------------------------------------------

/// Accepts `SessionCookie("player:<seed>")` / `Ticket("player:<seed>")` and
/// maps them to [player](`seed`); anything else is rejected.
pub struct TestVerifier;

impl SessionVerifier for TestVerifier {
    fn verify<'a>(
        &'a self,
        request: &'a UpgradeRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<VerifiedPrincipal, AuthError>> + Send + 'a>,
    > {
        let result = match &request.credential {
            None => Err(AuthError {
                reason: AuthFailureReason::MissingCredential,
            }),
            Some(credential) => {
                let value = match credential {
                    Credential::SessionCookie(value) | Credential::Ticket(value) => value,
                };
                match value
                    .strip_prefix("player:")
                    .and_then(|seed| seed.parse::<u128>().ok())
                {
                    Some(seed) => Ok(VerifiedPrincipal {
                        player_id: player(seed),
                        auth_method: credential.auth_method(),
                        verified_at: std::time::UNIX_EPOCH,
                    }),
                    None => Err(AuthError {
                        reason: AuthFailureReason::InvalidCredential,
                    }),
                }
            }
        };
        Box::pin(std::future::ready(result))
    }
}

// ---------------------------------------------------------------------------
// Recording publisher
// ---------------------------------------------------------------------------

/// Captures every publication for §4.4 / §8.8 assertions.
#[derive(Default)]
pub struct RecordingPublisher {
    publications: Mutex<Vec<Publication>>,
}

impl EventPublisher for RecordingPublisher {
    fn publish(&self, publication: Publication) {
        self.publications.lock().unwrap().push(publication);
    }
}

impl RecordingPublisher {
    pub fn count(&self) -> usize {
        self.publications.lock().unwrap().len()
    }

    pub fn events(&self) -> Vec<GameEventEnvelope> {
        self.publications
            .lock()
            .unwrap()
            .iter()
            .filter_map(|publication| match publication {
                Publication::Event(envelope) => Some(envelope.clone()),
                Publication::Snapshot(_) => None,
            })
            .collect()
    }

    pub fn snapshots(&self) -> Vec<GameSnapshot> {
        self.publications
            .lock()
            .unwrap()
            .iter()
            .filter_map(|publication| match publication {
                Publication::Snapshot(snapshot) => Some(snapshot.clone()),
                Publication::Event(_) => None,
            })
            .collect()
    }

    /// `("event" | "snapshot", version)` pairs in publication order.
    pub fn sequence(&self) -> Vec<(&'static str, u64)> {
        self.publications
            .lock()
            .unwrap()
            .iter()
            .map(|publication| match publication {
                Publication::Event(envelope) => ("event", envelope.version.0),
                Publication::Snapshot(snapshot) => ("snapshot", snapshot.version.0),
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

pub struct Harness {
    pub registry: GameRegistry,
    pub publisher: Arc<RecordingPublisher>,
}

impl Harness {
    pub fn new() -> Self {
        Self::with_seed(42)
    }

    pub fn with_seed(seed: u64) -> Self {
        let publisher = Arc::new(RecordingPublisher::default());
        let registry = GameRegistry::new(GameRegistryConfig {
            verifier: Arc::new(TestVerifier),
            publisher: publisher.clone(),
            rng: Box::new(StdRng::seed_from_u64(seed)),
            clock: Arc::new(|| FIXED_TIME.to_string()),
        });
        Self {
            registry,
            publisher,
        }
    }
}

/// A created game plus its invitation token.
pub struct CreatedGame {
    pub game_id: GameId,
    pub token: String,
}

/// Create → join → start with White as the creator.
pub fn active_game(h: &Harness) -> CreatedGame {
    let white = player(1);
    let black = player(2);
    let created = create(h, white, Color::White, 100);
    h.registry
        .submit(black, &join_cmd(created.game_id, &created.token, 101, 0))
        .expect("join must succeed");
    h.registry
        .submit(white, &start_cmd(created.game_id, 102, AFTER_JOIN_VERSION))
        .expect("start must succeed");
    created
}

pub fn create(h: &Harness, by: PlayerId, color: Color, cmd: u128) -> CreatedGame {
    match h
        .registry
        .submit(by, &create_game_cmd(color, cmd))
        .expect("create must succeed")
    {
        game_server::Submission::Acked(CommandAck::GameCreated {
            game_id,
            invitation_token,
            ..
        }) => CreatedGame {
            game_id,
            token: invitation_token.as_str().to_string(),
        },
        other => panic!("unexpected ack: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Command constructors
// ---------------------------------------------------------------------------

pub fn create_game_cmd(color: Color, cmd: u128) -> Command {
    Command::CreateGame {
        color,
        command_id: command_id(cmd),
    }
}

pub fn join_cmd(game_id: GameId, token: &str, cmd: u128, expected: u64) -> Command {
    Command::JoinGame {
        game_id,
        invitation_token: InvitationToken::new(token),
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn start_cmd(game_id: GameId, cmd: u128, expected: u64) -> Command {
    Command::StartGame {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn move_cmd(game_id: GameId, uci: &str, cmd: u128, expected: u64) -> Command {
    Command::MakeMove {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
        uci: uci.to_string(),
    }
}

pub fn claim_draw_cmd(game_id: GameId, rule: DrawRule, cmd: u128, expected: u64) -> Command {
    Command::ClaimDraw {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
        rule,
    }
}

pub fn offer_draw_cmd(game_id: GameId, cmd: u128, expected: u64) -> Command {
    Command::OfferDraw {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn cancel_draw_offer_cmd(game_id: GameId, cmd: u128, expected: u64) -> Command {
    Command::CancelDrawOffer {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn respond_draw_offer_cmd(game_id: GameId, accept: bool, cmd: u128, expected: u64) -> Command {
    Command::RespondDrawOffer {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
        accept,
    }
}

pub fn resign_cmd(game_id: GameId, cmd: u128, expected: u64) -> Command {
    Command::Resign {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn cancel_game_cmd(game_id: GameId, cmd: u128, expected: u64) -> Command {
    Command::CancelGame {
        game_id,
        command_id: command_id(cmd),
        expected_version: GameVersion(expected),
    }
}

pub fn request_sync_cmd(game_id: GameId) -> Command {
    Command::RequestSync {
        game_id,
        since_version: GameVersion(0),
    }
}

// ---------------------------------------------------------------------------
// Flow helpers
// ---------------------------------------------------------------------------

/// Play `ucis` alternating White/Black from the post-start version, asserting
/// every move is accepted; returns the acceptances in order.
pub fn play_moves(
    h: &Harness,
    game: &CreatedGame,
    ucis: &[&str],
    cmd_base: u128,
) -> Vec<MoveAcceptance> {
    let white = player(1);
    let black = player(2);
    ucis.iter()
        .enumerate()
        .map(|(index, uci)| {
            let by = if index % 2 == 0 { white } else { black };
            let expected = AFTER_START_VERSION + index as u64;
            match h
                .registry
                .submit(
                    by,
                    &move_cmd(game.game_id, uci, cmd_base + index as u128, expected),
                )
                .unwrap_or_else(|error| panic!("move {uci} rejected: {error:?}"))
            {
                game_server::Submission::Acked(CommandAck::MoveAccepted(acceptance)) => acceptance,
                other => panic!("unexpected ack for {uci}: {other:?}"),
            }
        })
        .collect()
}

/// Play the full shuffle cycle `rounds` times (4 plies per round).
pub fn play_shuffle_rounds(h: &Harness, game: &CreatedGame, rounds: usize, cmd_base: u128) {
    let ucis: Vec<&str> = SHUFFLE_CYCLE
        .iter()
        .cycle()
        .take(rounds * SHUFFLE_CYCLE.len())
        .copied()
        .collect();
    play_moves(h, game, &ucis, cmd_base);
}

// ---------------------------------------------------------------------------
// Assertion helpers
// ---------------------------------------------------------------------------

pub fn assert_error(error: &GameError, code: chess_models::ErrorCode, subcode: Option<&str>) {
    assert_eq!(error.code, code, "wrong error code: {error:?}");
    assert_eq!(
        error.subcode.as_deref(),
        subcode,
        "wrong subcode for {code:?}: {error:?}"
    );
}

pub fn expect_err(result: Result<game_server::Submission, GameError>) -> GameError {
    match result {
        Err(error) => error,
        Ok(submission) => panic!("expected an error, got {submission:?}"),
    }
}

pub fn ack_version(ack: &CommandAck) -> u64 {
    match ack {
        CommandAck::GameCreated { version, .. } | CommandAck::CommandAccepted { version, .. } => {
            version.0
        }
        CommandAck::MoveAccepted(acceptance) => acceptance.version.0,
        CommandAck::DrawClaimResult { version, .. } => version.0,
    }
}

pub fn expect_ok(result: Result<Submission, GameError>) -> Submission {
    match result {
        Ok(submission) => submission,
        Err(error) => panic!("expected success, got {error:?}"),
    }
}

/// Unwrap an ack, panicking on any other submission or on an error.
pub fn expect_ack(result: Result<Submission, GameError>) -> CommandAck {
    match expect_ok(result) {
        Submission::Acked(ack) => ack,
        other => panic!("expected an ack, got {other:?}"),
    }
}

/// `RequestSync` for a seated player: returns the authoritative snapshot.
pub fn sync(h: &Harness, by: PlayerId, game_id: GameId) -> GameSnapshot {
    match expect_ok(h.registry.submit(by, &request_sync_cmd(game_id))) {
        Submission::Snapshot(snapshot) => snapshot,
        other => panic!("expected a snapshot, got {other:?}"),
    }
}

/// Build a connection session for `seed` without going through upgrade.
pub fn session_for(seed: u128) -> ConnectionSession {
    ConnectionSession::new(
        format!("conn-{seed}"),
        VerifiedPrincipal {
            player_id: player(seed),
            auth_method: AuthMethod::Cookie,
            verified_at: std::time::UNIX_EPOCH,
        },
    )
}

/// Run the registry's async upgrade path on the current thread.
pub fn upgrade(
    h: &Harness,
    connection_id: &str,
    credential: Option<Credential>,
) -> Result<ConnectionSession, AuthError> {
    futures::executor::block_on(h.registry.upgrade(
        connection_id,
        &UpgradeRequest {
            credential,
            game_id_hint: None,
        },
    ))
}

/// The fixed-time clock value every harness stamp carries.
pub fn fixed_time() -> String {
    FIXED_TIME.to_string()
}
