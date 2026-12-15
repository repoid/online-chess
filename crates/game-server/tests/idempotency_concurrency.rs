//! P3-M2 idempotency and concurrency acceptance (§8.2): the same command
//! replayed concurrently returns the identical ack exactly once, and racing
//! transitions commit exactly one winner under the per-game lock. Also pins
//! the create-replay cache's durability boundary (§8.8): in-memory only,
//! nothing survives a restart.

mod common;

use chess_models::{ErrorCode, GameEvent, GameResult, LifecycleState};
use common::*;
use game_server::{CommandAck, Submission};

/// Every thread sends the same `MakeMove` for White with the same
/// `command_id`; §8.2 steps 1–3 guarantee one committed transition and
/// identical replay acks for the losers.
#[test]
fn concurrent_duplicate_moves_replay_the_identical_ack() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);

    let acks: Vec<CommandAck> = std::thread::scope(|scope| {
        let harness = &h;
        let gid = game.game_id;
        (0..8u128)
            .map(|_| {
                scope.spawn(move || {
                    harness
                        .registry
                        .submit(white, &move_cmd(gid, "e2e4", 500, 2))
                })
            })
            .map(|handle| expect_ack(handle.join().unwrap()))
            .collect()
    });
    for ack in &acks {
        assert_eq!(ack, &acks[0], "replayed acks must be identical");
    }

    // Exactly one transition: one MoveApplied event, version 3, one move.
    let events = h.publisher.events();
    assert_eq!(events.len(), 4);
    assert!(matches!(events[3].event, GameEvent::MoveApplied(_)));
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 3);
    assert_eq!(snapshot.move_count, 1);
}

/// White resigns while Black offers a draw, both at `expected_version = 2`.
/// Whichever transition commits first, exactly one command succeeds and the
/// other is rejected — the game sits at version 3 either way.
#[test]
fn concurrent_resign_and_offer_draw_commit_exactly_one_transition() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let black = player(2);

    let results: Vec<Result<Submission, chess_models::GameError>> = std::thread::scope(|scope| {
        let harness = &h;
        let gid = game.game_id;
        let resign: Vec<_> = (0..4u128)
            .map(|i| {
                scope.spawn(move || harness.registry.submit(white, &resign_cmd(gid, 600 + i, 2)))
            })
            .collect();
        let offer: Vec<_> = (0..4u128)
            .map(|i| {
                scope.spawn(move || {
                    harness
                        .registry
                        .submit(black, &offer_draw_cmd(gid, 700 + i, 2))
                })
            })
            .collect();
        resign
            .into_iter()
            .chain(offer)
            .map(|handle| handle.join().unwrap())
            .collect()
    });

    let oks = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(oks, 1, "exactly one transition may commit: {results:?}");
    for result in &results {
        if let Err(error) = result {
            assert!(
                matches!(
                    error.subcode.as_deref(),
                    Some("already_finished")
                        | Some("version_mismatch")
                        | Some("offer_already_pending")
                ),
                "unexpected rejection: {error:?}"
            );
        }
    }

    // Version 3 either way; the state is consistent with the winner.
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 3);
    let events = h.publisher.events();
    assert_eq!(events.len(), 4, "3 lifecycle events + 1 transition");
    match &events[3].event {
        GameEvent::GameResigned {
            resigned_by,
            result,
        } => {
            assert_eq!(*resigned_by, white);
            assert_eq!(*result, GameResult::BlackWin);
            assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
            assert_eq!(snapshot.result, Some(GameResult::BlackWin));
        }
        GameEvent::DrawOffered { offerer_player_id } => {
            assert_eq!(*offerer_player_id, black);
            assert_eq!(snapshot.lifecycle_state, LifecycleState::Active);
            assert!(snapshot.pending_draw_offer.is_some());
        }
        other => panic!("unexpected transition event: {other:?}"),
    }
}

/// Two players offer a draw simultaneously: only one offer becomes pending;
/// the loser is rejected with `offer_already_pending` (the pending-offer
/// app-state check precedes the version check, §5.5).
#[test]
fn concurrent_double_draw_offer_admits_only_one() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let black = player(2);

    let results: Vec<Result<Submission, chess_models::GameError>> = std::thread::scope(|scope| {
        let harness = &h;
        let gid = game.game_id;
        let white_handle =
            scope.spawn(move || harness.registry.submit(white, &offer_draw_cmd(gid, 800, 2)));
        let black_handle =
            scope.spawn(move || harness.registry.submit(black, &offer_draw_cmd(gid, 801, 2)));
        vec![white_handle.join().unwrap(), black_handle.join().unwrap()]
    });

    let oks = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(oks, 1, "only one offer may commit: {results:?}");
    let loser = results.iter().find(|r| r.is_err()).unwrap();
    assert_error(
        loser.as_ref().unwrap_err(),
        ErrorCode::DrawOfferNotPending,
        Some("offer_already_pending"),
    );

    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 3);
    let offer = snapshot.pending_draw_offer.as_ref().expect("pending offer");
    assert!(offer.offerer_player_id == white || offer.offerer_player_id == black);
}

/// Eight players race to redeem the same invitation token (§9.6 bearer
/// semantics): exactly one seat assignment succeeds; every other redemption
/// is the indistinguishable `invalid_invitation`.
#[test]
fn concurrent_token_redemption_admits_only_one_joiner() {
    let h = Harness::new();
    let white = player(1);
    let game = create(&h, white, chess_models::Color::White, 100);

    let results: Vec<Result<Submission, chess_models::GameError>> = std::thread::scope(|scope| {
        let harness = &h;
        let gid = game.game_id;
        let token = game.token.as_str();
        (0..8u128)
            .map(|i| {
                let joiner = player(10 + i);
                scope.spawn(move || {
                    harness
                        .registry
                        .submit(joiner, &join_cmd(gid, token, 900 + i, 0))
                })
            })
            .map(|handle| handle.join().unwrap())
            .collect()
    });

    let oks = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(oks, 1, "exactly one joiner may commit: {results:?}");
    for result in &results {
        if let Err(error) = result {
            assert_error(error, ErrorCode::NotAuthorized, Some("invalid_invitation"));
        }
    }

    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 1);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Ready);
    assert_eq!(snapshot.seats.len(), 2);
}

/// Eight threads create a game with the same `(player, command_id)` (§8.8
/// two-phase create): all receive the identical `GameCreated` ack — same
/// game id and same invitation token — and exactly one game is created.
#[test]
fn concurrent_create_replays_the_identical_ack() {
    let h = Harness::new();
    let white = player(1);

    let acks: Vec<CommandAck> = std::thread::scope(|scope| {
        let harness = &h;
        (0..8u128)
            .map(|_| {
                scope.spawn(move || {
                    harness
                        .registry
                        .submit(white, &create_game_cmd(chess_models::Color::White, 950))
                })
            })
            .map(|handle| expect_ack(handle.join().unwrap()))
            .collect()
    });
    for ack in &acks {
        assert_eq!(ack, &acks[0], "create replays must be identical");
    }

    let events = h.publisher.events();
    assert_eq!(events.len(), 1, "exactly one game may be created");
    let GameEvent::GameCreated { .. } = events[0].event else {
        panic!("expected GameCreated, got {:?}", events[0].event);
    };

    let CommandAck::GameCreated { game_id, .. } = &acks[0] else {
        panic!("expected GameCreated ack, got {:?}", acks[0]);
    };
    let snapshot = sync(&h, white, *game_id);
    assert_eq!(snapshot.version.0, 0);
    assert_eq!(snapshot.seats.len(), 1);
}

/// §8.8 create-replay is backed by the in-memory response cache only: a
/// fresh registry — standing in for a restarted process — holds no games
/// and no replay records. This pins the P3-M2 boundary; restart *recovery*
/// of create replays is a P3-M3 durable-store property (multiplayer.md
/// §8.8), deliberately not claimed here.
#[test]
fn create_replay_does_not_survive_a_restart() {
    let h = Harness::new();
    let created = create(&h, player(1), chess_models::Color::White, 950);

    // A different seed keeps the restarted process from re-issuing the same
    // token, so the old secret is genuinely stale against the new game.
    let restarted = Harness::with_seed(43);

    // The old game is gone.
    let error = expect_err(
        restarted
            .registry
            .submit(player(1), &request_sync_cmd(created.game_id)),
    );
    assert_error(&error, ErrorCode::GameNotFound, None);

    // The replay record is gone too: the same command_id mints a brand-new
    // game instead of re-delivering the original ack.
    let again = create(&restarted, player(1), chess_models::Color::White, 950);
    assert_ne!(again.game_id, created.game_id);

    // The original invitation token is invalid against the new game.
    let error = expect_err(
        restarted
            .registry
            .submit(player(2), &join_cmd(again.game_id, &created.token, 951, 0)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));
}
