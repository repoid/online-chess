//! P3-M2 lifecycle acceptance (§5.1, §5.3, §5.5, §5.6, §6.1, §4.4).

mod common;

use chess_core::{ChessGame, ChessMove};
use chess_models::{
    Color, Command, DrawRule, ErrorCode, GameEvent, GameResult, GameVersion, LifecycleState,
    PendingDrawOffer,
};
use common::*;
use game_server::{CommandAck, Submission};

#[test]
fn create_join_start_advances_versions_and_publishes_events() {
    let h = Harness::new();
    let white = player(1);
    let black = player(2);

    // Create (§8.8): version 0, WaitingForPlayers, creator seated on White.
    let ack = expect_ack(
        h.registry
            .submit(white, &create_game_cmd(Color::White, 100)),
    );
    let (game_id, token) = match &ack {
        CommandAck::GameCreated {
            game_id,
            invitation_token,
            version,
            command_id: echoed_command_id,
        } => {
            assert_eq!(version.0, 0);
            assert_eq!(echoed_command_id.0, command_id(100).0);
            (*game_id, invitation_token.as_str().to_string())
        }
        other => panic!("unexpected ack: {other:?}"),
    };
    // §9.6: 32 bytes as URL-safe Base64 without padding is exactly 43 chars.
    assert_eq!(token.len(), 43);
    assert!(token
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));

    let snapshot = sync(&h, white, game_id);
    assert_eq!(snapshot.version.0, 0);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::WaitingForPlayers);
    assert_eq!(snapshot.seats.len(), 1);
    assert_eq!(snapshot.seats[0].player_id, white);
    assert_eq!(snapshot.seats[0].color, Color::White);
    assert_eq!(snapshot.side_to_move, Color::White);
    assert_eq!(snapshot.move_count, 0);
    assert_eq!(snapshot.result, None);
    assert_eq!(snapshot.initial_fen, ChessGame::new().to_fen());
    assert_eq!(snapshot.created_at, FIXED_TIME);

    // Creation publishes exactly one event and no snapshot (§4.4).
    assert_eq!(h.publisher.sequence(), vec![("event", 0)]);

    // Join (§5.2): version 1, Black seat, Ready.
    let ack = expect_ack(h.registry.submit(black, &join_cmd(game_id, &token, 101, 0)));
    assert_eq!(ack_version(&ack), 1);
    let snapshot = sync(&h, black, game_id);
    assert_eq!(snapshot.version.0, 1);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Ready);
    assert_eq!(snapshot.seats.len(), 2);

    // Start (§5.1): version 2, Active.
    let ack = expect_ack(h.registry.submit(white, &start_cmd(game_id, 102, 1)));
    assert_eq!(ack_version(&ack), 2);
    let snapshot = sync(&h, white, game_id);
    assert_eq!(snapshot.version.0, 2);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Active);
    assert_eq!(snapshot.side_to_move, Color::White);

    // §4.4: every lifecycle event carries its post-transition version in
    // the envelope; no snapshots are published for non-terminal transitions.
    let events = h.publisher.events();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].game_id, game_id);
    assert_eq!(events[0].version.0, 0);
    assert_eq!(
        events[0].event,
        GameEvent::GameCreated {
            creator_player_id: white,
            color: Color::White
        }
    );
    assert_eq!(events[1].version.0, 1);
    assert_eq!(
        events[1].event,
        GameEvent::GameJoined {
            player_id: black,
            color: Color::Black
        }
    );
    assert_eq!(events[2].version.0, 2);
    assert_eq!(events[2].event, GameEvent::GameStarted);
    assert!(h.publisher.snapshots().is_empty());
}

#[test]
fn terminal_move_publishes_move_applied_then_the_snapshot() {
    let h = Harness::new();
    let game = active_game(&h);

    // Fool's mate: plies 1–3 are non-terminal, ply 4 mates Black.
    let accepted = play_moves(&h, &game, &FOOLS_MATE, 200);
    assert_eq!(accepted.len(), 4);
    assert!(accepted[3].san.ends_with('#'));

    // Every acceptance is cross-checked against a chess-core replay.
    let mut expected = ChessGame::new();
    for (index, acceptance) in accepted.iter().enumerate() {
        expected
            .apply_move(ChessMove::parse_uci(FOOLS_MATE[index]).unwrap())
            .unwrap();
        assert_eq!(acceptance.version.0, 3 + index as u64);
        assert_eq!(
            acceptance.san,
            expected
                .history()
                .san_at(expected.move_count() - 1)
                .unwrap()
        );
        assert_eq!(acceptance.fen, expected.to_fen());
    }

    // §4.4 terminal delivery: plies 1–3 publish MoveApplied only; ply 4
    // publishes MoveApplied and the post-transition snapshot at version 6.
    assert_eq!(
        h.publisher.sequence(),
        vec![
            ("event", 0),
            ("event", 1),
            ("event", 2),
            ("event", 3),
            ("event", 4),
            ("event", 5),
            ("event", 6),
            ("snapshot", 6),
        ]
    );
    let events = h.publisher.events();
    assert_eq!(events.len(), 7);
    for (index, envelope) in events[3..].iter().enumerate() {
        assert_eq!(
            envelope.event,
            GameEvent::MoveApplied(accepted[index].clone())
        );
    }
    let snapshots = h.publisher.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].version.0, 6);
    assert_eq!(snapshots[0].lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshots[0].result, Some(GameResult::BlackWin));
    assert_eq!(snapshots[0].move_count, 4);
    assert_eq!(snapshots[0].side_to_move, Color::White);
    assert_eq!(snapshots[0].current_fen, expected.to_fen());

    // The game is over: further commands are rejected.
    let error = expect_err(
        h.registry
            .submit(player(1), &move_cmd(game.game_id, "d2d4", 299, 6)),
    );
    assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));
}

#[test]
fn resign_ends_the_game_and_rejects_later_commands() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let black = player(2);

    let ack = expect_ack(h.registry.submit(white, &resign_cmd(game.game_id, 200, 2)));
    assert!(matches!(ack, CommandAck::CommandAccepted { .. }));
    assert_eq!(ack_version(&ack), 3);

    let events = h.publisher.events();
    assert_eq!(events.len(), 4);
    assert_eq!(events[3].version.0, 3);
    assert_eq!(
        events[3].event,
        GameEvent::GameResigned {
            resigned_by: white,
            result: GameResult::BlackWin
        }
    );
    // §4.4 terminal delivery: resignation publishes the snapshot at v3.
    let snapshots = h.publisher.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].version.0, 3);
    assert_eq!(snapshots[0].lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshots[0].result, Some(GameResult::BlackWin));

    let error = expect_err(
        h.registry
            .submit(black, &move_cmd(game.game_id, "e7e5", 201, 3)),
    );
    assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));
    // The rejected command left the state untouched.
    assert_eq!(sync(&h, black, game.game_id).version.0, 3);
}

#[test]
fn cancel_game_respects_lifecycle_and_membership() {
    // D-1: cancellable while WaitingForPlayers.
    let h = Harness::new();
    let white = player(1);
    let game = create(&h, white, Color::White, 100);
    let ack = expect_ack(
        h.registry
            .submit(white, &cancel_game_cmd(game.game_id, 200, 0)),
    );
    assert_eq!(ack_version(&ack), 1);
    let events = h.publisher.events();
    assert_eq!(
        events[1].event,
        GameEvent::GameCancelled {
            cancelled_by: white
        }
    );
    assert_eq!(events[1].version.0, 1);
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshot.result, Some(GameResult::Cancelled));
    // Cancelling twice is rejected.
    let error = expect_err(
        h.registry
            .submit(white, &cancel_game_cmd(game.game_id, 201, 1)),
    );
    assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));

    // D-1: either seated player may cancel while Ready.
    let h = Harness::new();
    let black = player(2);
    let game = create(&h, white, Color::White, 100);
    expect_ack(
        h.registry
            .submit(black, &join_cmd(game.game_id, &game.token, 101, 0)),
    );
    let ack = expect_ack(
        h.registry
            .submit(black, &cancel_game_cmd(game.game_id, 200, 1)),
    );
    assert_eq!(ack_version(&ack), 2);
    let events = h.publisher.events();
    assert_eq!(
        events[2].event,
        GameEvent::GameCancelled {
            cancelled_by: black
        }
    );

    // An Active game cannot be cancelled (D-1: only before StartGame).
    let h = Harness::new();
    let game = active_game(&h);
    let error = expect_err(
        h.registry
            .submit(white, &cancel_game_cmd(game.game_id, 200, 2)),
    );
    assert_error(&error, ErrorCode::GameNotActive, None);

    // An unseated player cannot cancel.
    let h = Harness::new();
    let game = create(&h, white, Color::White, 100);
    let error = expect_err(
        h.registry
            .submit(player(9), &cancel_game_cmd(game.game_id, 200, 0)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("not_seated"));
}

#[test]
fn cancelled_game_rejects_later_commands_with_already_finished() {
    // §14A D-1 + §5.1: a cancelled game is `Finished`; every lifecycle
    // gate rejects post-cancellation commands with `already_finished`.
    // The `cancelled` subcode is reserved (§10, §14A D-1) and no P3-M2
    // command emits it.
    let h = Harness::new();
    let white = player(1);
    let game = create(&h, white, Color::White, 100);
    expect_ack(
        h.registry
            .submit(white, &cancel_game_cmd(game.game_id, 200, 0)),
    );

    // Every mutating gate against the cancelled game, submitted by the
    // seated creator at the current version so the lifecycle check — not
    // membership or version — decides: `already_finished`, never
    // `cancelled`.
    let rejected = [
        start_cmd(game.game_id, 201, 1),
        move_cmd(game.game_id, "e2e4", 202, 1),
        resign_cmd(game.game_id, 203, 1),
        offer_draw_cmd(game.game_id, 204, 1),
        claim_draw_cmd(game.game_id, DrawRule::ThreefoldRepetition, 205, 1),
        cancel_game_cmd(game.game_id, 206, 1),
    ];
    for command in &rejected {
        let error = expect_err(h.registry.submit(white, command));
        assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));
    }

    // The rejected commands left the state untouched.
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshot.result, Some(GameResult::Cancelled));
    assert_eq!(snapshot.version.0, 1);

    // JoinGame with the (now-expired) invitation token is a token-validity
    // error (§9.6), not a lifecycle error.
    let error = expect_err(
        h.registry
            .submit(player(2), &join_cmd(game.game_id, &game.token, 207, 1)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));
}

#[test]
fn draw_offer_accept_decline_cancel_and_gating() {
    // Accept: the game ends in a draw at the post-response version.
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let black = player(2);

    let ack = expect_ack(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 200, 2)),
    );
    assert_eq!(ack_version(&ack), 3);
    let snapshot = sync(&h, black, game.game_id);
    assert_eq!(
        snapshot.pending_draw_offer,
        Some(PendingDrawOffer {
            offerer_player_id: white,
            created_at_version: GameVersion(2),
        })
    );

    // The offerer cannot respond to their own offer.
    let error = expect_err(
        h.registry
            .submit(white, &respond_draw_offer_cmd(game.game_id, true, 201, 3)),
    );
    assert_error(&error, ErrorCode::DrawOfferNotPending, Some("not_opponent"));
    // A second offer while one is pending is rejected before the version check.
    let error = expect_err(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 202, 3)),
    );
    assert_error(
        &error,
        ErrorCode::DrawOfferNotPending,
        Some("offer_already_pending"),
    );

    // The opponent accepts at the current version (§5.5).
    let ack = expect_ack(
        h.registry
            .submit(black, &respond_draw_offer_cmd(game.game_id, true, 203, 3)),
    );
    assert_eq!(ack_version(&ack), 4);
    let events = h.publisher.events();
    assert_eq!(
        events.last().unwrap().event,
        GameEvent::DrawOfferResponded { accepted: true }
    );
    let snapshot = sync(&h, black, game.game_id);
    assert_eq!(snapshot.version.0, 4);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshot.result, Some(GameResult::Draw));
    assert_eq!(snapshot.pending_draw_offer, None);
    // Terminal transition: the snapshot is published at v4.
    assert!(h.publisher.snapshots().iter().any(|s| s.version.0 == 4));

    // Decline: the game stays Active and the offer is cleared.
    let h = Harness::new();
    let game = active_game(&h);
    expect_ack(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 200, 2)),
    );
    let ack = expect_ack(
        h.registry
            .submit(black, &respond_draw_offer_cmd(game.game_id, false, 201, 3)),
    );
    assert_eq!(ack_version(&ack), 4);
    let snapshot = sync(&h, black, game.game_id);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Active);
    assert_eq!(snapshot.pending_draw_offer, None);
    assert!(h.publisher.snapshots().is_empty());

    // Cancel by the offerer withdraws the offer.
    let h = Harness::new();
    let game = active_game(&h);
    expect_ack(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 200, 2)),
    );
    let ack = expect_ack(
        h.registry
            .submit(white, &cancel_draw_offer_cmd(game.game_id, 201, 3)),
    );
    assert_eq!(ack_version(&ack), 4);
    let events = h.publisher.events();
    assert_eq!(
        events.last().unwrap().event,
        GameEvent::DrawOfferCancelled {
            offerer_player_id: white
        }
    );
    assert_eq!(sync(&h, white, game.game_id).pending_draw_offer, None);

    // A non-offerer cannot cancel the offer.
    let h = Harness::new();
    let game = active_game(&h);
    expect_ack(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 200, 2)),
    );
    let error = expect_err(
        h.registry
            .submit(black, &cancel_draw_offer_cmd(game.game_id, 201, 3)),
    );
    assert_error(&error, ErrorCode::DrawOfferNotPending, Some("not_opponent"));

    // Gating: responding or cancelling with no pending offer.
    let h = Harness::new();
    let game = active_game(&h);
    let error = expect_err(
        h.registry
            .submit(black, &respond_draw_offer_cmd(game.game_id, true, 200, 2)),
    );
    assert_error(
        &error,
        ErrorCode::DrawOfferNotPending,
        Some("no_pending_offer"),
    );
    let error = expect_err(
        h.registry
            .submit(white, &cancel_draw_offer_cmd(game.game_id, 201, 2)),
    );
    assert_error(
        &error,
        ErrorCode::DrawOfferNotPending,
        Some("no_pending_offer"),
    );

    // §5.5: any accepted move clears a pending offer.
    let h = Harness::new();
    let game = active_game(&h);
    expect_ack(
        h.registry
            .submit(white, &offer_draw_cmd(game.game_id, 200, 2)),
    );
    let ack = expect_ack(
        h.registry
            .submit(white, &move_cmd(game.game_id, "e2e4", 201, 3)),
    );
    assert_eq!(ack_version(&ack), 4);
    assert_eq!(sync(&h, white, game.game_id).pending_draw_offer, None);
}

#[test]
fn threefold_claim_is_granted_and_ends_the_game() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);

    // Two shuffle rounds (8 plies) return every position to its third
    // occurrence: version 10, threefold claimable.
    play_shuffle_rounds(&h, &game, 2, 200);
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 10);
    assert!(snapshot.claimable_draws.threefold_repetition);
    assert!(!snapshot.claimable_draws.fifty_move);

    let claim = claim_draw_cmd(game.game_id, DrawRule::ThreefoldRepetition, 300, 10);
    let ack = expect_ack(h.registry.submit(white, &claim));
    match &ack {
        CommandAck::DrawClaimResult {
            command_id: echoed_command_id,
            version,
            granted,
            reason,
        } => {
            assert_eq!(echoed_command_id.0, command_id(300).0);
            assert_eq!(version.0, 11);
            assert!(*granted);
            assert_eq!(reason, "threefold_repetition");
        }
        other => panic!("unexpected ack: {other:?}"),
    }

    // §8.2 idempotency: the identical command replays the identical ack
    // without touching state or publications.
    let count = h.publisher.count();
    let replay = expect_ack(h.registry.submit(white, &claim));
    assert_eq!(replay, ack);
    assert_eq!(h.publisher.count(), count);
    // A different payload under the same key is a duplicate conflict.
    let conflicting = claim_draw_cmd(game.game_id, DrawRule::FiftyMove, 300, 10);
    let error = expect_err(h.registry.submit(white, &conflicting));
    assert_error(
        &error,
        ErrorCode::DuplicateCommand,
        Some("conflicting_payload"),
    );

    // §5.6: the granted claim publishes DrawClaimGranted and the terminal
    // snapshot, both at version 11.
    let events = h.publisher.events();
    assert_eq!(
        events.last().unwrap().event,
        GameEvent::DrawClaimGranted {
            rule: DrawRule::ThreefoldRepetition
        }
    );
    assert_eq!(events.last().unwrap().version.0, 11);
    let snapshots = h.publisher.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].version.0, 11);
    assert_eq!(snapshots[0].lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshots[0].result, Some(GameResult::Draw));

    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "b1c3", 301, 11)),
    );
    assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));
}

#[test]
fn non_claimable_draw_is_acked_without_a_transition() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let before = h.publisher.count();

    let claim = claim_draw_cmd(game.game_id, DrawRule::ThreefoldRepetition, 200, 2);
    let ack = expect_ack(h.registry.submit(white, &claim));
    match &ack {
        CommandAck::DrawClaimResult {
            version,
            granted,
            reason,
            ..
        } => {
            assert_eq!(version.0, 2);
            assert!(!*granted);
            assert_eq!(reason, "not_claimable");
        }
        other => panic!("unexpected ack: {other:?}"),
    }
    // §5.6: a failed claim is a processed command with a negative
    // evaluation — no transition, no version bump, no publication.
    assert_eq!(h.publisher.count(), before);
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 2);
    assert!(!snapshot.claimable_draws.threefold_repetition);
    // The replay returns the identical negative ack.
    let replay = expect_ack(h.registry.submit(white, &claim));
    assert_eq!(replay, ack);

    // A claim from the side not to move is inadmissible the same way.
    play_moves(&h, &game, &["e2e4"], 400);
    let error_claim = claim_draw_cmd(game.game_id, DrawRule::ThreefoldRepetition, 401, 3);
    let ack = expect_ack(h.registry.submit(white, &error_claim));
    match &ack {
        CommandAck::DrawClaimResult {
            version, granted, ..
        } => {
            assert_eq!(version.0, 3);
            assert!(!*granted);
        }
        other => panic!("unexpected ack: {other:?}"),
    }
}

#[test]
fn fivefold_repetition_ends_the_game_automatically() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);

    // Four shuffle rounds (16 plies): the start position occurs for the
    // fifth time on ply 16, which chess-core reports as a terminal draw.
    play_shuffle_rounds(&h, &game, 4, 200);
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 18);
    assert_eq!(snapshot.lifecycle_state, LifecycleState::Finished);
    assert_eq!(snapshot.result, Some(GameResult::Draw));
    assert_eq!(snapshot.move_count, 16);

    // 3 lifecycle events + 16 MoveApplied events, then the single terminal
    // snapshot at version 18.
    let events = h.publisher.events();
    assert_eq!(events.len(), 19);
    assert!(events[3..]
        .iter()
        .all(|envelope| matches!(envelope.event, GameEvent::MoveApplied(_))));
    let snapshots = h.publisher.snapshots();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].version.0, 18);
    let sequence = h.publisher.sequence();
    assert_eq!(sequence.last(), Some(&("snapshot", 18)));

    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "b1c3", 300, 18)),
    );
    assert_error(&error, ErrorCode::GameNotActive, Some("already_finished"));
}

#[test]
fn request_sync_and_ping() {
    let h = Harness::new();
    let game = active_game(&h);

    // A seated player receives the authoritative snapshot.
    let snapshot = sync(&h, player(2), game.game_id);
    assert_eq!(snapshot.version.0, AFTER_START_VERSION);
    assert_eq!(snapshot.game_id, game.game_id);

    // An unseated player is rejected.
    let error = expect_err(
        h.registry
            .submit(player(9), &request_sync_cmd(game.game_id)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("not_seated"));

    // An unknown game is GAME_NOT_FOUND with no subcode.
    let error = expect_err(
        h.registry
            .submit(player(1), &request_sync_cmd(game_id(12345))),
    );
    assert_error(&error, ErrorCode::GameNotFound, None);

    // Ping answers with Pong and publishes nothing (§4.2).
    let count = h.publisher.count();
    match expect_ok(h.registry.submit(player(1), &Command::Ping)) {
        Submission::Pong => {}
        other => panic!("unexpected submission: {other:?}"),
    }
    assert_eq!(h.publisher.count(), count);
}
