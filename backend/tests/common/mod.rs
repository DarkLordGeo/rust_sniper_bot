#![allow(dead_code)]
use std::sync::Arc;

use serde::Deserialize;
use sniper::config::Config;
use sniper::domain::{ConnectionState, EventSource};
use sniper::ingestion::LogNotification;
use sniper::state::{AppState, EngineState};
use sqlx::PgPool;

pub fn app_state(pool: PgPool) -> AppState {
    let config = Arc::new(Config::for_tests("postgres://unused"));
    let engine = Arc::new(EngineState::new("demo", "test", ConnectionState::Connected));
    AppState::new(pool, config, engine)
}

#[derive(Debug, Deserialize)]
pub struct Fixture {
    pub signature: String,
    pub slot: u64,
    pub expected_mint: String,
    pub expected_quote_mint: Option<String>,
    pub failed: bool,
    pub logs: Vec<String>,
}

pub fn mainnet_fixtures() -> Vec<Fixture> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures");
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("mainnet_create_")).collect();
    paths.sort();
    assert!(!paths.is_empty(), "no mainnet fixtures found");
    paths.iter().map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()).collect()
}

impl Fixture {
    pub fn notification(&self) -> LogNotification {
        LogNotification { signature: self.signature.clone(), slot: self.slot, logs: self.logs.clone(), failed: self.failed, source: EventSource::Replay }
    }
}
