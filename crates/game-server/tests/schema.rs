//! Real-PostgreSQL schema and constraint tests for the P3-M3.2 initial
//! migration (`crates/game-server/migrations/0001_init.sql`, multiplayer.md
//! §7.3 / plan §12 stage M1).
//!
//! Policy (multiplayer.md §12.1): these tests validate the actual schema and
//! constraints against a real PostgreSQL server. Set `DATABASE_URL` to run
//! them; without it every test prints a skip note and returns (the documented
//! fallback — the in-memory suite covers application logic, not PG semantics).
//!
//! Each test runs in its own freshly created schema (unique name, `search_path`
//! set on every pooled connection), so tests are parallel-safe and leave the
//! shared database clean.

use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::{AssertSqlSafe, Error};
use uuid::Uuid;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Connect to `DATABASE_URL`, create a fresh schema, and apply the migration.
/// Returns `None` when `DATABASE_URL` is unset (skip path).
async fn fresh_pool() -> Option<(PgPool, String)> {
    let url = std::env::var("DATABASE_URL").ok()?;
    let schema = format!("m32_{}", Uuid::new_v4().simple());
    let schema_for_pool = schema.clone();
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .after_connect(move |conn, _meta| {
            let schema = schema_for_pool.clone();
            Box::pin(async move {
                sqlx::query(AssertSqlSafe(format!("SET search_path TO {schema}")))
                    .execute(&mut *conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .expect("connect to DATABASE_URL");
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&pool)
        .await
        .expect("create test schema");
    sqlx::raw_sql(include_str!("../migrations/0001_init.sql"))
        .execute(&pool)
        .await
        .expect("apply 0001_init.sql");
    Some((pool, schema))
}

fn sqlstate(err: &Error) -> Option<String> {
    match err {
        Error::Database(db) => db.code().as_deref().map(ToString::to_string),
        other => panic!("expected a database error, got {other:?}"),
    }
}

async fn seed_game(pool: &PgPool, id: Uuid, state: &str) {
    sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash) \
         VALUES ($1, $2, $3, now(), now(), decode(repeat('00', 32), 'hex'))",
    )
    .bind(id)
    .bind(state)
    .bind(START_FEN)
    .execute(pool)
    .await
    .expect("seed game");
}

async fn seat(pool: &PgPool, game: Uuid, player: Uuid, color: &str) {
    sqlx::query("INSERT INTO game_players (game_id, player_id, color, joined_at) VALUES ($1, $2, $3, now())")
        .bind(game)
        .bind(player)
        .bind(color)
        .execute(pool)
        .await
        .expect("seat player");
}

async fn drop_schema(pool: &PgPool, schema: &str) {
    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(pool)
        .await
        .expect("drop test schema");
}

fn skip_note() {
    eprintln!("DATABASE_URL not set; skipping real-PG test (fallback per §12.1)");
}

#[tokio::test]
async fn games_lifecycle_result_check() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    seed_game(&pool, Uuid::new_v4(), "active").await;

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'finished', $2, now(), now(), decode(repeat('00', 32), 'hex'), NULL)",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "finished without result must fail"
    );

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'active', $2, now(), now(), decode(repeat('00', 32), 'hex'), 'white_win')",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "result before finish must fail"
    );

    sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'finished', $2, now(), now(), decode(repeat('00', 32), 'hex'), 'draw')",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .expect("finished with result accepted");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn games_finished_with_result_accepted() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };

    sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'finished', $2, now(), now(), decode(repeat('00', 32), 'hex'), 'draw')",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .expect("finished with result accepted");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn games_archived_with_result_accepted() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };

    sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'archived', $2, now(), now(), decode(repeat('00', 32), 'hex'), 'white_win')",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .expect("archived with retained result accepted");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn games_archived_without_result_rejected() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'archived', $2, now(), now(), decode(repeat('00', 32), 'hex'), NULL)",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "archived without result must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn games_non_terminal_with_result_rejected() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, result) \
         VALUES ($1, 'active', $2, now(), now(), decode(repeat('00', 32), 'hex'), 'white_win')",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "non-terminal state with result must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn invitation_token_hash_length_check() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash) \
         VALUES ($1, 'waiting_for_players', $2, now(), now(), decode(repeat('00', 31), 'hex'))",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "31-byte token hash must fail"
    );

    seed_game(&pool, Uuid::new_v4(), "waiting_for_players").await;

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn pending_draw_offer_pair_check() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    let offerer = Uuid::new_v4();
    seed_game(&pool, game, "waiting_for_players").await;
    seat(&pool, game, offerer, "white").await;

    let err = sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = $1, pending_draw_offer_created_at_version = NULL WHERE id = $2",
    )
    .bind(offerer)
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "offerer without version must fail"
    );

    let err = sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = NULL, pending_draw_offer_created_at_version = 3 WHERE id = $1",
    )
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "version without offerer must fail"
    );

    sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = $1, pending_draw_offer_created_at_version = 3 WHERE id = $2",
    )
    .bind(offerer)
    .bind(game)
    .execute(&pool)
    .await
    .expect("pair set together accepted");

    sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = NULL, pending_draw_offer_created_at_version = NULL WHERE id = $1",
    )
    .bind(game)
    .execute(&pool)
    .await
    .expect("both NULL accepted");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn seat_uniqueness_and_color_check() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    let first = Uuid::new_v4();
    seed_game(&pool, game, "waiting_for_players").await;
    seat(&pool, game, first, "white").await;

    let err = sqlx::query(
        "INSERT INTO game_players (game_id, player_id, color, joined_at) VALUES ($1, $2, 'white', now())",
    )
    .bind(game)
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "duplicate color must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_players (game_id, player_id, color, joined_at) VALUES ($1, $2, 'black', now())",
    )
    .bind(game)
    .bind(first)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "player holding both seats must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_players (game_id, player_id, color, joined_at) VALUES ($1, $2, 'red', now())",
    )
    .bind(game)
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "invalid color must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn move_index_constraints() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    seed_game(&pool, game, "active").await;

    sqlx::query(
        "INSERT INTO game_moves (game_id, ply, uci, created_at) VALUES ($1, 1, 'e2e4', now())",
    )
    .bind(game)
    .execute(&pool)
    .await
    .expect("first move accepted");

    let err = sqlx::query(
        "INSERT INTO game_moves (game_id, ply, uci, created_at) VALUES ($1, 1, 'e7e5', now())",
    )
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "duplicate ply must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_moves (game_id, ply, uci, created_at) VALUES ($1, 0, 'a1b2', now())",
    )
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "ply 0 must fail");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn command_record_constraints() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    let player = Uuid::new_v4();
    let command = Uuid::new_v4();
    seed_game(&pool, game, "active").await;

    sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 32), 'hex'), 1, '{\"v\":1}', now())",
    )
    .bind(game)
    .bind(player)
    .bind(command)
    .execute(&pool)
    .await
    .expect("first command record accepted");

    let err = sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 32), 'hex'), 2, '{\"v\":1}', now())",
    )
    .bind(game)
    .bind(player)
    .bind(command)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "duplicate (game, player, command) must fail"
    );

    sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 32), 'hex'), 1, '{\"v\":1}', now())",
    )
    .bind(game)
    .bind(Uuid::new_v4())
    .bind(command)
    .execute(&pool)
    .await
    .expect("same command id under a different player accepted");

    let err = sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 31), 'hex'), 1, '{\"v\":1}', now())",
    )
    .bind(game)
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "31-byte payload hash must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 32), 'hex'), -1, '{\"v\":1}', now())",
    )
    .bind(game)
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "negative resulting_version must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn create_request_constraints() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    let player = Uuid::new_v4();
    let command = Uuid::new_v4();
    seed_game(&pool, game, "waiting_for_players").await;

    sqlx::query(
        "INSERT INTO create_requests (player_id, command_id, payload_hash, game_id, created_at) \
         VALUES ($1, $2, decode(repeat('00', 32), 'hex'), $3, now())",
    )
    .bind(player)
    .bind(command)
    .bind(game)
    .execute(&pool)
    .await
    .expect("first create request accepted");

    let err = sqlx::query(
        "INSERT INTO create_requests (player_id, command_id, payload_hash, game_id, created_at) \
         VALUES ($1, $2, decode(repeat('00', 32), 'hex'), $3, now())",
    )
    .bind(player)
    .bind(command)
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "duplicate (player, command) must fail"
    );

    sqlx::query(
        "INSERT INTO create_requests (player_id, command_id, payload_hash, game_id, created_at) \
         VALUES ($1, $2, decode(repeat('00', 32), 'hex'), $3, now())",
    )
    .bind(Uuid::new_v4())
    .bind(command)
    .bind(game)
    .execute(&pool)
    .await
    .expect("same command id under a different player accepted");

    let err = sqlx::query(
        "INSERT INTO create_requests (player_id, command_id, payload_hash, game_id, created_at) \
         VALUES ($1, $2, decode(repeat('00', 31), 'hex'), $3, now())",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "31-byte payload hash must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn outbox_version_kind_constraints_and_defaults() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    seed_game(&pool, game, "waiting_for_players").await;

    sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 0, 'event', '{\"v\":1}')")
        .bind(game)
        .execute(&pool)
        .await
        .expect("version-0 event accepted");

    let err = sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 0, 'snapshot', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "version-0 snapshot must fail"
    );

    sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 1, 'event', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .expect("version-1 event accepted");

    let err = sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 1, 'event', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23505"),
        "duplicate (game, version, kind) must fail"
    );

    sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 1, 'snapshot', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .expect("same version, other kind accepted");

    let err = sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 2, 'move', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "invalid kind must fail"
    );

    let err = sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, -1, 'event', '{}')")
        .bind(game)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23514"),
        "negative version must fail"
    );

    let defaults: (i32, Option<Uuid>, bool) = sqlx::query_as(
        "SELECT attempts, claim_token, created_at IS NOT NULL FROM notification_outbox \
         WHERE game_id = $1 AND version = 1 AND kind = 'event'",
    )
    .bind(game)
    .fetch_one(&pool)
    .await
    .expect("read defaults");
    assert_eq!(defaults.0, 0, "attempts defaults to 0");
    assert!(
        defaults.1.is_some(),
        "claim_token defaults to a generated UUID"
    );
    assert!(defaults.2, "created_at defaults to now()");

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn outbox_head_index_and_claim_ordering() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    seed_game(&pool, game, "active").await;

    for (version, kind) in [(3, "event"), (5, "snapshot"), (5, "event"), (4, "event")] {
        sqlx::query(
            "INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, $2, $3, '{}')",
        )
        .bind(game)
        .bind(version)
        .bind(kind)
        .execute(&pool)
        .await
        .expect("seed outbox row");
    }

    let index: (String,) = sqlx::query_as(
        "SELECT indexdef FROM pg_indexes WHERE indexname = 'idx_outbox_head' AND schemaname = current_schema()",
    )
    .fetch_one(&pool)
    .await
    .expect("idx_outbox_head exists");
    assert!(
        index.0.contains("dispatched_at IS NULL"),
        "head index must be partial: {}",
        index.0
    );

    let ordered: Vec<(i64, String)> = sqlx::query_as(
        "SELECT version, kind FROM notification_outbox WHERE game_id = $1 AND dispatched_at IS NULL \
         ORDER BY version ASC, (kind = 'snapshot')::int ASC, id ASC",
    )
    .bind(game)
    .fetch_all(&pool)
    .await
    .expect("read ordering");
    let expected: Vec<(i64, String)> = vec![
        (3, "event".to_string()),
        (4, "event".to_string()),
        (5, "event".to_string()),
        (5, "snapshot".to_string()),
    ];
    assert_eq!(
        ordered, expected,
        "ordering key must rank event before snapshot at equal version (§7.3d)"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn pending_offer_composite_fk() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let game = Uuid::new_v4();
    let offerer = Uuid::new_v4();
    seed_game(&pool, game, "waiting_for_players").await;

    let err = sqlx::query(
        "INSERT INTO games (id, lifecycle_state, initial_fen, created_at, updated_at, invitation_token_hash, pending_draw_offer_player_id, pending_draw_offer_created_at_version) \
         VALUES ($1, 'waiting_for_players', $2, now(), now(), decode(repeat('00', 32), 'hex'), $3, 0)",
    )
    .bind(Uuid::new_v4())
    .bind(START_FEN)
    .bind(offerer)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "unseated offerer must fail"
    );

    seat(&pool, game, offerer, "white").await;

    sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = $1, pending_draw_offer_created_at_version = 0 WHERE id = $2",
    )
    .bind(offerer)
    .bind(game)
    .execute(&pool)
    .await
    .expect("seated offerer accepted");

    let err = sqlx::query(
        "UPDATE games SET pending_draw_offer_player_id = $1, pending_draw_offer_created_at_version = 0 WHERE id = $2",
    )
    .bind(Uuid::new_v4())
    .bind(game)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "unseated offerer via UPDATE must fail"
    );

    drop_schema(&pool, &schema).await;
}

#[tokio::test]
async fn foreign_keys_to_games() {
    let Some((pool, schema)) = fresh_pool().await else {
        skip_note();
        return;
    };
    let missing = Uuid::new_v4();
    let player = Uuid::new_v4();

    let err = sqlx::query(
        "INSERT INTO game_players (game_id, player_id, color, joined_at) VALUES ($1, $2, 'white', now())",
    )
    .bind(missing)
    .bind(player)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "game_players FK must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_moves (game_id, ply, uci, created_at) VALUES ($1, 1, 'e2e4', now())",
    )
    .bind(missing)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "game_moves FK must fail"
    );

    let err = sqlx::query(
        "INSERT INTO game_commands (game_id, player_id, command_id, payload_hash, resulting_version, ack_payload, created_at) \
         VALUES ($1, $2, $3, decode(repeat('00', 32), 'hex'), 1, '{}', now())",
    )
    .bind(missing)
    .bind(player)
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "game_commands FK must fail"
    );

    let err = sqlx::query(
        "INSERT INTO create_requests (player_id, command_id, payload_hash, game_id, created_at) \
         VALUES ($1, $2, decode(repeat('00', 32), 'hex'), $3, now())",
    )
    .bind(player)
    .bind(Uuid::new_v4())
    .bind(missing)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "create_requests FK must fail"
    );

    let err = sqlx::query("INSERT INTO notification_outbox (game_id, version, kind, payload) VALUES ($1, 0, 'event', '{}')")
        .bind(missing)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        sqlstate(&err).as_deref(),
        Some("23503"),
        "notification_outbox FK must fail"
    );

    drop_schema(&pool, &schema).await;
}
