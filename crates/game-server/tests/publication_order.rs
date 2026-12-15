//! Per-game publication ordering (§8.2 step 11): events for one game reach
//! the publisher in commit-version order, and a slow publisher for one game
//! never blocks another game.
//!
//! The ordering bug (publishing after releasing the per-game lock, and
//! `create_game` taking no game lock at all) lived in a scheduling window
//! with no injectable hook *inside the publisher*, so a gate at the
//! `publish` call alone cannot force the bad interleaving. The two race
//! tests below close the gap with a *presence-window probe*: while the
//! first publication for a game is held gated, the test asserts that no
//! second publication for that game can arrive. The fixed implementation
//! holds the per-game lock across publication, so the second command is
//! locked out and the probe always times out; the pre-fix implementation
//! released the lock before publishing, so the second command committed
//! and reached `publish` within microseconds and the probe reliably
//! catches it. The window is the only timing element and it is pointed in
//! the safe direction: it proves absence, never presence.
//!
//! All tests use a gated publisher that holds each gated publication at
//! the `publish` call, in FIFO order, while the test drives concurrent
//! commands. Under the fixed implementation every assertion below holds
//! deterministically.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use chess_models::{Color, GameId, GameResult, LifecycleState, PlayerId};
use game_server::{
    CommandAck, EventPublisher, GameRegistry, GameRegistryConfig, Publication, Submission,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

use common::*;

/// How long the presence-window probe waits for an arrival that must not
/// happen. Only a racing thread that committed and published while the
/// earlier publication was still gated can produce an arrival here, and
/// that takes microseconds; the window is generous so the probe is
/// deterministic in both directions.
const PRESENCE_WINDOW: Duration = Duration::from_millis(250);

// ---------------------------------------------------------------------------
// Gated publisher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Event,
    Snapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Arrival {
    kind: Kind,
    version: u64,
    game_id: GameId,
}

fn describe(publication: &Publication) -> Arrival {
    match publication {
        Publication::Event(envelope) => Arrival {
            kind: Kind::Event,
            version: envelope.version.0,
            game_id: envelope.game_id,
        },
        Publication::Snapshot(snapshot) => Arrival {
            kind: Kind::Snapshot,
            version: snapshot.version.0,
            game_id: snapshot.game_id,
        },
    }
}

struct Gate {
    arrived: usize,
    released: usize,
    delivered: Vec<Arrival>,
}

/// A publisher the test gates: while closed, publications for `gate_game`
/// (or for every game while `gate_game` is `None`) signal arrival on the
/// channel and block until released, in FIFO order. Everything else is
/// delivered immediately. `delivered` records delivery order. The
/// [Condvar] guards [Gate] and must only be signalled under `gate`.
struct GatedPublisher {
    open: AtomicBool,
    gate_game: Mutex<Option<GameId>>,
    tx: Mutex<mpsc::Sender<Arrival>>,
    gate: Mutex<Gate>,
    cond: Condvar,
}

impl GatedPublisher {
    fn new() -> (Arc<Self>, Receiver<Arrival>) {
        let (tx, rx) = mpsc::channel();
        let publisher = Arc::new(Self {
            open: AtomicBool::new(true),
            gate_game: Mutex::new(None),
            tx: Mutex::new(tx),
            gate: Mutex::new(Gate {
                arrived: 0,
                released: 0,
                delivered: Vec::new(),
            }),
            cond: Condvar::new(),
        });
        (publisher, rx)
    }

    fn close(&self) {
        self.open.store(false, Ordering::SeqCst);
    }

    fn set_gate_game(&self, game_id: GameId) {
        *self.gate_game.lock().unwrap() = Some(game_id);
    }

    /// The next gated publication, FIFO.
    fn arrival(&self, rx: &Receiver<Arrival>) -> Arrival {
        rx.recv().expect("a gated publication must arrive")
    }

    /// Release the oldest still-blocked gated publication.
    fn release_next(&self) {
        let mut gate = self.gate.lock().unwrap();
        gate.released += 1;
        self.cond.notify_all();
    }

    /// `("event" | "snapshot", version, game_id)` in delivery order.
    fn sequence(&self) -> Vec<(&'static str, u64, GameId)> {
        self.gate
            .lock()
            .unwrap()
            .delivered
            .iter()
            .map(|arrival| match arrival.kind {
                Kind::Event => ("event", arrival.version, arrival.game_id),
                Kind::Snapshot => ("snapshot", arrival.version, arrival.game_id),
            })
            .collect()
    }
}

impl EventPublisher for GatedPublisher {
    fn publish(&self, publication: Publication) {
        let arrival = describe(&publication);
        let gated = {
            let gate_game = self.gate_game.lock().unwrap();
            !self.open.load(Ordering::SeqCst) && gate_game.is_none_or(|id| id == arrival.game_id)
        };
        if !gated {
            let mut gate = self.gate.lock().unwrap();
            gate.delivered.push(arrival);
            self.cond.notify_all();
            return;
        }
        self.tx
            .lock()
            .unwrap()
            .send(arrival)
            .expect("receiver alive");
        let mut gate = self.gate.lock().unwrap();
        let index = gate.arrived;
        gate.arrived += 1;
        while gate.released <= index {
            gate = self.cond.wait(gate).unwrap();
        }
        gate.delivered.push(arrival);
        self.cond.notify_all();
    }
}

// ---------------------------------------------------------------------------
// Registry construction
// ---------------------------------------------------------------------------

fn gated_registry(publisher: Arc<GatedPublisher>) -> Arc<GameRegistry> {
    Arc::new(GameRegistry::new(GameRegistryConfig {
        verifier: Arc::new(TestVerifier),
        publisher,
        rng: Box::new(StdRng::seed_from_u64(42)),
        clock: Arc::new(|| FIXED_TIME.to_string()),
    }))
}

/// Create a game ungated; returns its id and invitation token.
fn create_inline(
    registry: &GameRegistry,
    by: PlayerId,
    color: Color,
    cmd: u128,
) -> (GameId, String) {
    match registry
        .submit(by, &create_game_cmd(color, cmd))
        .expect("create must succeed")
    {
        Submission::Acked(CommandAck::GameCreated {
            game_id,
            invitation_token,
            ..
        }) => (game_id, invitation_token.as_str().to_string()),
        other => panic!("unexpected ack: {other:?}"),
    }
}

/// Create → join → start ungated; returns the game id.
fn active_game_inline(registry: &GameRegistry) -> GameId {
    let white = player(1);
    let black = player(2);
    let (game_id, token) = create_inline(registry, white, Color::White, 100);
    registry
        .submit(black, &join_cmd(game_id, &token, 101, 0))
        .expect("join must succeed");
    registry
        .submit(white, &start_cmd(game_id, 102, AFTER_JOIN_VERSION))
        .expect("start must succeed");
    game_id
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn create_publishes_before_any_later_command_for_the_game() {
    let (publisher, rx) = GatedPublisher::new();
    publisher.close();
    let registry = gated_registry(publisher.clone());
    let white = player(1);

    // The creator submits CreateGame: it commits and blocks inside the
    // publish call while still holding the game's lock.
    let create = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(white, &create_game_cmd(Color::White, 100))
    });
    let first = publisher.arrival(&rx);
    assert_eq!(first.kind, Kind::Event);
    assert_eq!(first.version, 0);
    let game_id = first.game_id;

    // A seated player's CancelGame is valid the moment the game exists, but
    // it must not commit — let alone publish — ahead of GameCreated.
    let cancel = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(white, &cancel_game_cmd(game_id, 200, 0))
    });

    // Presence-window probe: while GameCreated is gated, CancelGame must
    // not publish. The pre-fix implementation held no game lock across
    // publication (create_game took no game lock at all), so CancelGame
    // committed at version 1 and reached the publisher within microseconds,
    // arriving here while GameCreated was still gated. Under the fixed
    // implementation CancelGame blocks on the game lock the create thread
    // holds across publication, so nothing can arrive and the probe times
    // out.
    assert!(
        matches!(
            rx.recv_timeout(PRESENCE_WINDOW),
            Err(RecvTimeoutError::Timeout)
        ),
        "CancelGame published ahead of the gated GameCreated"
    );

    // Release GameCreated; the create thread finishes, then CancelGame
    // commits at version 1 and its publication arrives.
    publisher.release_next();
    let created = create
        .join()
        .expect("create thread must not panic")
        .expect("create must succeed");
    assert!(matches!(
        created,
        Submission::Acked(CommandAck::GameCreated { .. })
    ));
    let second = publisher.arrival(&rx);
    assert_eq!(second.kind, Kind::Event);
    assert_eq!(second.version, 1);
    assert_eq!(second.game_id, game_id);
    publisher.release_next();
    // CancelGame is terminal (§4.4): the event is followed by the
    // post-transition snapshot at the same version.
    let third = publisher.arrival(&rx);
    assert_eq!(third.kind, Kind::Snapshot);
    assert_eq!(third.version, 1);
    assert_eq!(third.game_id, game_id);
    publisher.release_next();
    let cancelled = cancel
        .join()
        .expect("cancel thread must not panic")
        .expect("cancel must succeed");
    match cancelled {
        Submission::Acked(CommandAck::CommandAccepted { version, .. }) => {
            assert_eq!(version.0, 1);
        }
        other => panic!("unexpected ack: {other:?}"),
    }

    assert_eq!(
        publisher.sequence(),
        vec![
            ("event", 0, game_id),
            ("event", 1, game_id),
            ("snapshot", 1, game_id),
        ],
    );
    // The cancelled game is terminal (§14A D-1).
    match expect_ok(registry.submit(white, &request_sync_cmd(game_id))) {
        Submission::Snapshot(snapshot) => {
            assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
            assert_eq!(snapshot.result, Some(GameResult::Cancelled));
        }
        other => panic!("expected a snapshot, got {other:?}"),
    }
}

#[test]
fn consecutive_commands_publish_in_commit_order() {
    let (publisher, rx) = GatedPublisher::new();
    let registry = gated_registry(publisher.clone());
    let white = player(1);
    let black = player(2);

    // Setup runs ungated: create → join → start (version 2).
    let game_id = active_game_inline(&registry);

    publisher.close();
    // White's first move commits at version 3 and blocks at the publish
    // call, still holding the game's lock.
    let first_move = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(white, &move_cmd(game_id, "e2e4", 300, AFTER_START_VERSION))
    });
    let arrival = publisher.arrival(&rx);
    assert_eq!(
        (arrival.kind, arrival.version, arrival.game_id),
        (Kind::Event, 3, game_id)
    );

    // Black's reply is legal and version-correct, but it must not commit —
    // let alone publish — before the first move's publication is delivered.
    let second_move = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(black, &move_cmd(game_id, "e7e5", 301, 3))
    });

    // Presence-window probe: while move 1's publication is gated, move 2
    // must not publish. The pre-fix implementation released the per-game
    // lock before publishing, so move 2 committed at version 4 and reached
    // the publisher within microseconds, arriving here while move 1's
    // publication was still gated. Under the fixed implementation move 2
    // blocks on the game lock the first move thread holds across
    // publication, so nothing can arrive and the probe times out.
    assert!(
        matches!(
            rx.recv_timeout(PRESENCE_WINDOW),
            Err(RecvTimeoutError::Timeout)
        ),
        "move 2 published ahead of the gated move 1"
    );

    publisher.release_next();
    first_move
        .join()
        .expect("move thread must not panic")
        .expect("move must succeed");
    let arrival = publisher.arrival(&rx);
    assert_eq!(
        (arrival.kind, arrival.version, arrival.game_id),
        (Kind::Event, 4, game_id)
    );
    publisher.release_next();
    second_move
        .join()
        .expect("move thread must not panic")
        .expect("move must succeed");

    // Full delivery order: create v0, join v1, start v2, move v3, move v4.
    assert_eq!(
        publisher.sequence(),
        vec![
            ("event", 0, game_id),
            ("event", 1, game_id),
            ("event", 2, game_id),
            ("event", 3, game_id),
            ("event", 4, game_id),
        ],
    );
}

#[test]
fn terminal_transition_publishes_event_then_snapshot_at_the_same_version() {
    let (publisher, rx) = GatedPublisher::new();
    let registry = gated_registry(publisher.clone());
    let white = player(1);

    let game_id = active_game_inline(&registry);

    publisher.close();
    let resign = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(white, &resign_cmd(game_id, 400, AFTER_START_VERSION))
    });
    // The terminal transition publishes the event first, then the
    // post-transition snapshot — both at version 3, both gated.
    let event = publisher.arrival(&rx);
    assert_eq!(
        (event.kind, event.version, event.game_id),
        (Kind::Event, 3, game_id)
    );
    publisher.release_next();
    let snapshot = publisher.arrival(&rx);
    assert_eq!(
        (snapshot.kind, snapshot.version, snapshot.game_id),
        (Kind::Snapshot, 3, game_id)
    );
    publisher.release_next();
    let resigned = resign
        .join()
        .expect("resign thread must not panic")
        .expect("resign must succeed");
    match resigned {
        Submission::Acked(CommandAck::CommandAccepted { version, .. }) => {
            assert_eq!(version.0, 3);
        }
        other => panic!("unexpected ack: {other:?}"),
    }

    assert_eq!(
        publisher.sequence(),
        vec![
            ("event", 0, game_id),
            ("event", 1, game_id),
            ("event", 2, game_id),
            ("event", 3, game_id),
            ("snapshot", 3, game_id),
        ],
    );
}

#[test]
fn a_gated_publication_never_blocks_another_game() {
    let (publisher, rx) = GatedPublisher::new();
    let registry = gated_registry(publisher.clone());
    let white = player(1);

    // Two games created ungated; only X's publications are gated.
    let (x, _) = create_inline(&registry, white, Color::White, 500);
    let (y, _) = create_inline(&registry, white, Color::White, 501);
    publisher.set_gate_game(x);
    publisher.close();

    // Cancelling X commits and blocks inside the publish call.
    let cancel_x = thread::spawn({
        let registry = Arc::clone(&registry);
        move || registry.submit(white, &cancel_game_cmd(x, 502, 0))
    });
    let arrival = publisher.arrival(&rx);
    assert_eq!(
        (arrival.kind, arrival.version, arrival.game_id),
        (Kind::Event, 1, x)
    );

    // While X's publication is gated, Y's cancel completes end to end on
    // this thread: commit *and* publication, unblocked.
    let cancel_y = registry
        .submit(white, &cancel_game_cmd(y, 503, 0))
        .expect("Y must not be blocked by X's gated publication");
    match cancel_y {
        Submission::Acked(CommandAck::CommandAccepted { version, .. }) => {
            assert_eq!(version.0, 1);
        }
        other => panic!("unexpected ack: {other:?}"),
    }

    // X's cancel is terminal (§4.4): release its event publication, then
    // its snapshot publication.
    publisher.release_next();
    let snapshot = publisher.arrival(&rx);
    assert_eq!(
        (snapshot.kind, snapshot.version, snapshot.game_id),
        (Kind::Snapshot, 1, x)
    );
    publisher.release_next();
    cancel_x
        .join()
        .expect("cancel thread must not panic")
        .expect("cancel must succeed");

    // Delivery order: X created, Y created, Y cancelled (event + snapshot,
    // delivered while X was still gated), then X cancelled.
    assert_eq!(
        publisher.sequence(),
        vec![
            ("event", 0, x),
            ("event", 0, y),
            ("event", 1, y),
            ("snapshot", 1, y),
            ("event", 1, x),
            ("snapshot", 1, x),
        ],
    );
}
