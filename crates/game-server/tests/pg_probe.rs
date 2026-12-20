#![cfg(test)]

use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;

async fn fresh_pool() -> Option<(sqlx::PgPool, String)> {
    let url = std::env::var("DATABASE_URL").ok()?;
    let schema = format!("probe_{}", Uuid::new_v4().simple());
    let schema_for_pool = schema.clone();
    let pool = PgPoolOptions::new()
        .max_connections(2)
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
        .ok()?;
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&pool)
        .await
        .ok()?;
    Some((pool, schema))
}

#[tokio::test]
async fn probe_string_to_timestamptz_plain() {
    let Some((pool, _schema)) = fresh_pool().await else {
        eprintln!("SKIP: DATABASE_URL unset");
        return;
    };
    sqlx::query("CREATE TABLE probe (id INT PRIMARY KEY, ts TIMESTAMPTZ NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();

    let rfc = "2026-12-20T13:36:12Z";
    let res = sqlx::query("INSERT INTO probe (id, ts) VALUES (1, $1::timestamptz)")
        .bind(rfc)
        .execute(&pool)
        .await;
    match res {
        Ok(_) => println!("PROBE ::timestamptz bind: OK"),
        Err(e) => println!("PROBE ::timestamptz bind: ERR {e}"),
    }

    let res = sqlx::query("INSERT INTO probe (id, ts) VALUES (2, CAST($1 AS timestamptz))")
        .bind(rfc)
        .execute(&pool)
        .await;
    match res {
        Ok(_) => println!("PROBE CAST bind: OK"),
        Err(e) => println!("PROBE CAST bind: ERR {e}"),
    }

    let row = sqlx::query("SELECT ts FROM probe WHERE id = 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    match row.try_get::<String, _>(0) {
        Ok(v) => println!("PROBE read String: OK {v}"),
        Err(e) => println!("PROBE read String: ERR {e}"),
    }

    let row = sqlx::query("SELECT ts::text FROM probe WHERE id = 2")
        .fetch_one(&pool)
        .await
        .unwrap();
    match row.try_get::<String, _>(0) {
        Ok(v) => println!("PROBE read ::text as String: OK {v}"),
        Err(e) => println!("PROBE read ::text as String: ERR {e}"),
    }
}