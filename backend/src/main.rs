use std::sync::Arc;

use anyhow::Context;
use serde_json::json;
use sniper::{
    api,
    config::{Config, IngestionMode},
    domain::{ConnectionState, LogLevel, WsMessage},
    ingestion,
    state::{AppState, EngineState},
    storage, telemetry,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Optional .env, searched from the working directory upwards (so `cargo run`
    // inside backend/ finds the repository-root .env).
    let _ = dotenvy::dotenv();
    let config = Arc::new(Config::from_env()?);
    telemetry::init(config.log_format);

    let pool = storage::connect(config.database_url.expose()).await.context("connecting to PostgreSQL (is it running? see README)")?;
    storage::MIGRATOR.run(&pool).await.context("running migrations")?;

    let mode = match config.ingestion_mode {
        IngestionMode::Demo => "demo",
        IngestionMode::Live => "live",
        IngestionMode::Off => "off",
    };
    let initial = if config.ingestion_mode == IngestionMode::Off { ConnectionState::Disabled } else { ConnectionState::Connecting };
    let engine = Arc::new(EngineState::new(mode, config.provider_label(), initial));
    let state = AppState::new(pool.clone(), config.clone(), engine);

    if let Ok(row) = storage::insert_engine_event(&pool, LogLevel::Info, "engine_started",
        &format!("engine started in {mode} mode (paper trading only)"),
        json!({ "mode": mode, "provider": config.provider_label(), "version": env!("CARGO_PKG_VERSION") })).await
    {
        state.publish(WsMessage::EngineLog(row));
    }
    tracing::info!(mode, provider = %config.provider_label(), addr = %config.bind_addr, "starting (PAPER TRADING ONLY)");

    let tasks = ingestion::spawn(&state);
    let listener = tokio::net::TcpListener::bind(config.bind_addr).await.with_context(|| format!("binding {}", config.bind_addr))?;
    axum::serve(listener, api::router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("shutdown requested");
        })
        .await?;
    for t in tasks {
        t.abort();
    }
    Ok(())
}
