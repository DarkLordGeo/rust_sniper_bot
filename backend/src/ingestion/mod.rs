//! Ingestion: event sources (demo / live WebSocket / replay) feed raw log
//! notifications through an mpsc channel into the [`pipeline::Pipeline`].
//! Sources know nothing about risk, storage or strategies.

pub mod backoff;
pub mod dedup;
pub mod demo;
pub mod live;
pub mod pipeline;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc, task::JoinHandle};

use crate::config::IngestionMode;
use crate::domain::{ConnectionState, EventSource, WsMessage};
use crate::state::AppState;

/// One transaction's logs, as delivered by `logsSubscribe` (or synthesized).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogNotification {
    pub signature: String,
    pub slot: u64,
    pub logs: Vec<String>,
    /// The transaction failed on-chain; its events did not take effect.
    pub failed: bool,
    pub source: EventSource,
}

#[derive(Debug)]
pub enum IngestMsg {
    Notification(LogNotification),
    Connection { state: ConnectionState, detail: String },
}

/// Spawn the configured source, the pipeline and the status ticker.
pub fn spawn(state: &AppState) -> Vec<JoinHandle<()>> {
    let (tx, rx) = mpsc::channel::<IngestMsg>(4096);
    let mut handles = Vec::new();
    let cfg = &state.config;
    match cfg.ingestion_mode {
        IngestionMode::Demo => {
            let seed = cfg.demo.seed.unwrap_or_else(rand::random);
            handles.push(tokio::spawn(demo::run(Duration::from_millis(cfg.demo.interval_ms), seed, tx)));
        }
        IngestionMode::Live => {
            let live = cfg.live.as_ref().expect("validated in Config::from_env");
            let src = live::LiveSource::new(live.ws_url.expose().to_owned(), live.commitment.clone());
            handles.push(tokio::spawn(live::run(src, tx)));
        }
        IngestionMode::Off => drop(tx),
    }
    handles.push(tokio::spawn(pipeline::Pipeline::new(state.clone()).run(rx)));

    let ticker_state = state.clone();
    handles.push(tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            if ticker_state.events.receiver_count() > 0 {
                ticker_state.publish(WsMessage::EngineStatus(ticker_state.engine.snapshot()));
            }
        }
    }));
    handles
}
