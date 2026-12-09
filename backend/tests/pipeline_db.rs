//! Pipeline + storage + API + WebSocket tests. Need DATABASE_URL (a server where
//! the user may CREATE DATABASE); `sqlx::test` gives each test a fresh database
//! with all migrations applied, which doubles as the migration test.
mod common;

use axum::body::Body;
use futures_util::StreamExt;
use http_body_util::BodyExt;
use sniper::{api, ingestion::demo::DemoGenerator, ingestion::pipeline::Pipeline};
use sqlx::PgPool;
use tower::ServiceExt;

async fn get(app: axum::Router, uri: &str) -> (u16, serde_json::Value) {
    let res = app.oneshot(axum::http::Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
    let status = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn migrations_create_schema_and_forbid_real_trades(pool: PgPool) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema='public' AND table_name <> '_sqlx_migrations' ORDER BY 1")
        .fetch_all(&pool).await.unwrap();
    assert_eq!(tables, ["engine_events", "paper_positions", "paper_trades", "risk_assessments", "strategies", "token_events", "tokens"]);
    // The CHECK (simulated) guard rejects any non-simulated trade row.
    let err = sqlx::query("INSERT INTO paper_trades (id, position_id, mint, side, status, requested_lamports, simulated) VALUES (gen_random_uuid(), gen_random_uuid(), 'm', 'buy', 'filled', 1, false)")
        .execute(&pool).await.unwrap_err();
    assert!(err.to_string().contains("violates"), "{err}");
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn replaying_real_transactions_twice_stores_each_token_once(pool: PgPool) {
    let state = common::app_state(pool.clone());
    let fixtures = common::mainnet_fixtures();
    let mut pipeline = Pipeline::new(state.clone());
    for fx in &fixtures {
        let out = pipeline.process(fx.notification()).await;
        assert_eq!((out.created, out.decode_errors, out.storage_errors), (1, 0, 0));
    }
    // Same pipeline: caught by the in-memory signature set.
    for fx in &fixtures {
        assert_eq!(pipeline.process(fx.notification()).await.duplicates, 1);
    }
    // Fresh pipeline (e.g. after restart): caught by the DB unique constraint.
    let mut restarted = Pipeline::new(state);
    for fx in &fixtures {
        let out = restarted.process(fx.notification()).await;
        assert_eq!((out.created, out.duplicates), (0, 1));
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM tokens WHERE source='replay'").fetch_one(&pool).await.unwrap();
    assert_eq!(n as usize, fixtures.len());
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM token_events").fetch_one(&pool).await.unwrap();
    assert_eq!(events as usize, fixtures.len());
    let risks: i64 = sqlx::query_scalar("SELECT count(*) FROM risk_assessments").fetch_one(&pool).await.unwrap();
    assert_eq!(risks as usize, fixtures.len());
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn failed_and_corrupt_events_are_counted_and_logged(pool: PgPool) {
    let state = common::app_state(pool.clone());
    let mut pipeline = Pipeline::new(state.clone());
    let mut n = common::mainnet_fixtures().remove(0).notification();
    n.failed = true;
    assert!(pipeline.process(n.clone()).await.skipped_failed_tx);

    n.failed = false;
    n.signature.push('x');
    for line in n.logs.iter_mut().filter(|l| l.starts_with("Program data: ")) {
        line.truncate(60); // corrupt every event payload
    }
    let out = pipeline.process(n).await;
    assert!(out.decode_errors >= 1 && out.created == 0, "{out:?}");
    let logged: i64 = sqlx::query_scalar("SELECT count(*) FROM engine_events WHERE kind='decode_error'").fetch_one(&pool).await.unwrap();
    assert!(logged >= 1);
    assert_eq!(state.engine.snapshot().counters.failed_tx_skipped, 1);
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn demo_stream_yields_mixed_verdicts(pool: PgPool) {
    let state = common::app_state(pool.clone());
    let mut pipeline = Pipeline::new(state);
    let mut generator = DemoGenerator::new(42);
    for _ in 0..80 {
        pipeline.process(generator.next(1_765_000_000).1).await;
    }
    let verdicts: Vec<(String, i64)> = sqlx::query_as("SELECT verdict, count(*) FROM risk_assessments GROUP BY 1 ORDER BY 1")
        .fetch_all(&pool).await.unwrap();
    let get = |v: &str| verdicts.iter().find(|(k, _)| k == v).map_or(0, |(_, c)| *c);
    assert!(get("reject") > 0 && get("insufficient_data") > 0, "{verdicts:?}");
    assert_eq!(get("eligible"), 0, "without authority/holder data nothing may be eligible");
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn rest_endpoints(pool: PgPool) {
    let state = common::app_state(pool.clone());
    let fx = common::mainnet_fixtures().remove(0);
    Pipeline::new(state.clone()).process(fx.notification()).await;
    let app = api::router(state);

    let (s, health) = get(app.clone(), "/health").await;
    assert_eq!((s, health["status"].as_str(), health["live_trading_enabled"].as_bool()), (200, Some("ok"), Some(false)));

    let (s, list) = get(app.clone(), "/api/tokens").await;
    assert_eq!(s, 200);
    assert_eq!(list[0]["mint"], fx.expected_mint.as_str());
    assert!(list[0]["price_sol"].as_f64().is_some() || fx.expected_quote_mint.is_some());

    let (s, detail) = get(app.clone(), &format!("/api/tokens/{}", fx.expected_mint)).await;
    assert_eq!(s, 200);
    assert_eq!(detail["events"][0]["event_type"], "create");
    assert!(detail["risk"]["findings"].as_array().unwrap().len() >= 10);

    assert_eq!(get(app.clone(), "/api/tokens/So11111111111111111111111111111111111111112").await.0, 404);
    assert_eq!(get(app.clone(), "/api/tokens/not-a-key").await.0, 400);
    assert_eq!(get(app.clone(), "/api/tokens?verdict=safe").await.0, 400);

    let (s, stats) = get(app.clone(), "/api/statistics").await;
    assert_eq!((s, stats["tokens"]["detected"].as_i64(), stats["simulated"].as_bool()), (200, Some(1), Some(true)));

    for path in ["/api/positions", "/api/trades", "/api/engine/events", "/api/engine/status"] {
        assert_eq!(get(app.clone(), path).await.0, 200, "{path}");
    }
    let (_, settings) = get(app.clone(), "/api/settings").await;
    let text = settings.to_string();
    assert!(!text.contains("postgres://") && !text.contains("api-key"), "settings leak secrets: {text}");
}

#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]
async fn websocket_pushes_status_and_new_tokens(pool: PgPool) {
    let state = common::app_state(pool);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, api::router(state.clone())).into_future());

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws")).await.unwrap();
    let first: serde_json::Value = serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
    assert_eq!(first["type"], "engine_status");
    assert_eq!(first["data"]["paper_trading_only"], true);

    let fx = common::mainnet_fixtures().remove(0);
    Pipeline::new(state).process(fx.notification()).await;
    let mut seen = Vec::new();
    while seen.len() < 2 {
        let msg = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
        let v: serde_json::Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
        if v["type"] != "engine_status" {
            seen.push(v);
        }
    }
    assert_eq!(seen[0]["type"], "token_detected");
    assert_eq!(seen[0]["data"]["mint"], fx.expected_mint.as_str());
    assert_eq!(seen[1]["type"], "risk_updated");
}
