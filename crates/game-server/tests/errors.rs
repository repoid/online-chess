//! P3-M2 error taxonomy acceptance (§10): every code/subcode/classification
//! the server can emit, plus the membership, token, lifecycle, version, and
//! duplicate-command rejections that produce them.

mod common;

use chess_models::{ErrorClassification, ErrorCode, GameVersion};
use common::*;
use game_server::error as err;

/// One row of the taxonomy pin table: the constructed error, its expected
/// code, subcode, classification, and carried version.
type ErrorCase<'a> = (
    chess_models::GameError,
    ErrorCode,
    Option<&'a str>,
    ErrorClassification,
    Option<u64>,
);

#[test]
fn error_constructors_pin_the_taxonomy() {
    let cases: Vec<ErrorCase<'_>> = vec![
        (
            err::unauthenticated(),
            ErrorCode::Unauthenticated,
            Some("upgrade_rejected"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::not_authorized("not_seated"),
            ErrorCode::NotAuthorized,
            Some("not_seated"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::game_not_found(),
            ErrorCode::GameNotFound,
            None,
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::game_full("seats_taken"),
            ErrorCode::GameFull,
            Some("seats_taken"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::seat_taken("seat_taken"),
            ErrorCode::SeatTaken,
            Some("seat_taken"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::game_not_active(None),
            ErrorCode::GameNotActive,
            None,
            ErrorClassification::Terminal,
            None,
        ),
        // `cancelled` is reserved in §10; the constructor still supports it.
        (
            err::game_not_active(Some("cancelled")),
            ErrorCode::GameNotActive,
            Some("cancelled"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::not_your_turn(),
            ErrorCode::NotYourTurn,
            Some("wrong_color"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::stale_version(GameVersion(7)),
            ErrorCode::StaleVersion,
            Some("version_mismatch"),
            ErrorClassification::RequiresSync,
            Some(7),
        ),
        (
            err::illegal_move("malformed_uci"),
            ErrorCode::IllegalMove,
            Some("malformed_uci"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::duplicate_command("conflicting_payload"),
            ErrorCode::DuplicateCommand,
            Some("conflicting_payload"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::draw_offer_not_pending("no_pending_offer"),
            ErrorCode::DrawOfferNotPending,
            Some("no_pending_offer"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::invalid_command("unknown_variant"),
            ErrorCode::InvalidCommand,
            Some("unknown_variant"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::protocol_version_unsupported(),
            ErrorCode::ProtocolVersionUnsupported,
            Some("major_mismatch"),
            ErrorClassification::Terminal,
            None,
        ),
        (
            err::internal(),
            ErrorCode::InternalError,
            Some("internal"),
            ErrorClassification::Retryable,
            None,
        ),
    ];
    for (error, code, subcode, classification, current) in cases {
        assert_eq!(error.code, code);
        assert_eq!(error.subcode.as_deref(), subcode);
        assert_eq!(error.classification, classification);
        assert_eq!(error.current_version.map(|v| v.0), current);
    }
}

#[test]
fn unseated_players_are_rejected_for_every_seated_command() {
    let h = Harness::new();
    let game = active_game(&h);
    let stranger = player(9);

    let commands = [
        start_cmd(game.game_id, 200, 2),
        move_cmd(game.game_id, "e2e4", 201, 2),
        claim_draw_cmd(
            game.game_id,
            chess_models::DrawRule::ThreefoldRepetition,
            202,
            2,
        ),
        offer_draw_cmd(game.game_id, 203, 2),
        resign_cmd(game.game_id, 204, 2),
        cancel_game_cmd(game.game_id, 205, 2),
    ];
    for command in commands {
        let error = expect_err(h.registry.submit(stranger, &command));
        assert_error(&error, ErrorCode::NotAuthorized, Some("not_seated"));
    }
    // Nothing was accepted: the state is untouched.
    assert_eq!(
        sync(&h, player(1), game.game_id).version.0,
        AFTER_START_VERSION
    );
}

#[test]
fn a_seated_player_cannot_join_their_own_game() {
    let h = Harness::new();
    let white = player(1);
    let game = create(&h, white, chess_models::Color::White, 100);

    // Already seated ⇒ SEAT_TAKEN/same_player_both_seats, *before* any token
    // handling: the token stays valid for the real joiner.
    let error = expect_err(
        h.registry
            .submit(white, &join_cmd(game.game_id, &game.token, 200, 0)),
    );
    assert_error(&error, ErrorCode::SeatTaken, Some("same_player_both_seats"));

    let black = player(2);
    let ack = expect_ack(
        h.registry
            .submit(black, &join_cmd(game.game_id, &game.token, 201, 0)),
    );
    assert_eq!(ack_version(&ack), 1);
}

#[test]
fn every_token_failure_is_the_indistinguishable_invalid_invitation() {
    let h = Harness::new();
    let white = player(1);
    let black = player(2);
    let third = player(3);
    let game = create(&h, white, chess_models::Color::White, 100);

    // A second, unrelated game gives a valid-format token that matches
    // nothing in the first game.
    let other = create(&h, white, chess_models::Color::White, 101);

    // 1. Malformed token (not 32 bytes of URL-safe Base64).
    let error = expect_err(
        h.registry
            .submit(black, &join_cmd(game.game_id, "e2e", 200, 0)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));

    // 2. Valid format but padded (44 chars) — not the canonical encoding.
    let padded = format!("{}=", game.token);
    assert_eq!(padded.len(), 44);
    let error = expect_err(
        h.registry
            .submit(black, &join_cmd(game.game_id, &padded, 201, 0)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));

    // 3. Valid token for a different game (digest mismatch).
    let error = expect_err(
        h.registry
            .submit(black, &join_cmd(game.game_id, &other.token, 202, 0)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));

    // 4. A valid, unconsumed token joins successfully.
    let ack = expect_ack(
        h.registry
            .submit(black, &join_cmd(game.game_id, &game.token, 203, 0)),
    );
    assert_eq!(ack_version(&ack), 1);

    // 5. The same token is now consumed: a third player is rejected — the
    //    identical error as every other token failure above.
    let error = expect_err(
        h.registry
            .submit(third, &join_cmd(game.game_id, &game.token, 204, 1)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));

    // 6. Even after the game has started the token stays unusable.
    expect_ack(h.registry.submit(white, &start_cmd(game.game_id, 205, 1)));
    let error = expect_err(
        h.registry
            .submit(third, &join_cmd(game.game_id, &game.token, 206, 2)),
    );
    assert_error(&error, ErrorCode::NotAuthorized, Some("invalid_invitation"));

    // The rejected joins left the game at version 2 (started, two seats).
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 2);
    assert_eq!(snapshot.seats.len(), 2);
}

#[test]
fn unknown_games_are_game_not_found_without_a_subcode() {
    let h = Harness::new();
    let missing = game_id(12345);

    let error = expect_err(
        h.registry
            .submit(player(1), &move_cmd(missing, "e2e4", 200, 0)),
    );
    assert_error(&error, ErrorCode::GameNotFound, None);
    let error = expect_err(h.registry.submit(player(1), &start_cmd(missing, 201, 0)));
    assert_error(&error, ErrorCode::GameNotFound, None);
    // JoinGame short-circuits to GAME_NOT_FOUND before token validation.
    let error = expect_err(
        h.registry
            .submit(player(1), &join_cmd(missing, "e2e", 202, 0)),
    );
    assert_error(&error, ErrorCode::GameNotFound, None);
}

#[test]
fn lifecycle_and_turn_errors_on_an_active_game() {
    let h = Harness::new();
    let game = active_game(&h);
    let white = player(1);
    let black = player(2);

    // StartGame on an already Active game: no subcode (§5.1).
    let error = expect_err(h.registry.submit(white, &start_cmd(game.game_id, 200, 2)));
    assert_error(&error, ErrorCode::GameNotActive, None);

    // Wrong color: Black cannot move first (turn precedes the version check,
    // so this is NOT_YOUR_TURN even though the version is current).
    let error = expect_err(
        h.registry
            .submit(black, &move_cmd(game.game_id, "e7e5", 201, 2)),
    );
    assert_error(&error, ErrorCode::NotYourTurn, Some("wrong_color"));

    // Malformed UCI: syntax fails before legality.
    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "e2e", 202, 2)),
    );
    assert_error(&error, ErrorCode::IllegalMove, Some("malformed_uci"));

    // Well-formed but illegal: syntax passes, chess-core rejects.
    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "e2e5", 203, 2)),
    );
    assert_error(&error, ErrorCode::IllegalMove, Some("not_a_legal_move"));

    // Stale version: carries the authoritative current version (§10).
    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "e2e4", 204, 0)),
    );
    assert_error(&error, ErrorCode::StaleVersion, Some("version_mismatch"));
    assert_eq!(error.current_version, Some(GameVersion(2)));
    assert_eq!(error.classification, ErrorClassification::RequiresSync);

    // None of the rejected commands moved the game or published anything.
    assert_eq!(sync(&h, white, game.game_id).version.0, 2);
    assert_eq!(h.publisher.count(), 3); // create + join + start events only
}

#[test]
fn start_game_requires_both_seats() {
    let h = Harness::new();
    let white = player(1);
    let game = create(&h, white, chess_models::Color::White, 100);

    let error = expect_err(h.registry.submit(white, &start_cmd(game.game_id, 200, 0)));
    assert_error(&error, ErrorCode::GameNotActive, Some("not_started"));
    assert_eq!(sync(&h, white, game.game_id).version.0, 0);
}

#[test]
fn duplicate_command_keys_with_different_payloads_conflict() {
    let h = Harness::new();
    let white = player(1);

    // CreateGame: same (player, command_id), different color.
    expect_ack(
        h.registry
            .submit(white, &create_game_cmd(chess_models::Color::White, 100)),
    );
    let error = expect_err(
        h.registry
            .submit(white, &create_game_cmd(chess_models::Color::Black, 100)),
    );
    assert_error(
        &error,
        ErrorCode::DuplicateCommand,
        Some("conflicting_payload"),
    );

    // MakeMove: same (game, player, command_id), different UCI.
    let game = active_game(&h);
    expect_ack(
        h.registry
            .submit(white, &move_cmd(game.game_id, "e2e4", 200, 2)),
    );
    let error = expect_err(
        h.registry
            .submit(white, &move_cmd(game.game_id, "d2d4", 200, 2)),
    );
    assert_error(
        &error,
        ErrorCode::DuplicateCommand,
        Some("conflicting_payload"),
    );
    // The conflicting command changed nothing.
    let snapshot = sync(&h, white, game.game_id);
    assert_eq!(snapshot.version.0, 3);
    assert_eq!(snapshot.move_count, 1);
}
