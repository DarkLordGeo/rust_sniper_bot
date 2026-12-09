//! Shared application state: DB pool, config, engine status and the
//! broadcast channel feeding dashboard WebSocket clients.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::config::Config;
use crate::domain::{ConnectionState, EngineCounters, EngineStatus, WsMessage};

#[derive(Default)]
pub struct Counters {
    pub notifications: AtomicU64,
    pub tokens_detected: AtomicU64,
    pub duplicates: AtomicU64,
    pub decode_errors: AtomicU64,
    pub failed_tx_skipped: AtomicU64,
    pub truncated_logs: AtomicU64,
    pub reconnects: AtomicU64,
    pub storage_errors: AtomicU64,
}

impl Counters {
    pub fn inc(c: &AtomicU64) {
        c.fetch_add(1, Relaxed);
    }
    fn snapshot(&self) -> EngineCounters {
        EngineCounters {
            notifications: self.notifications.load(Relaxed),
            tokens_detected: self.tokens_detected.load(Relaxed),
            duplicates: self.duplicates.load(Relaxed),
            decode_errors: self.decode_errors.load(Relaxed),
            failed_tx_skipped: self.failed_tx_skipped.load(Relaxed),
            truncated_logs: self.truncated_logs.load(Relaxed),
            reconnects: self.reconnects.load(Relaxed),
            storage_errors: self.storage_errors.load(Relaxed),
        }
    }
}

pub struct EngineState {
    pub mode: String,
    pub provider: String,
    pub started_at: DateTime<Utc>,
    pub counters: Counters,
    connection: Mutex<ConnectionState>,
    last_event_at: Mutex<Option<DateTime<Utc>>>,
    /// 0 = no slot seen yet.
    last_slot: AtomicU64,
}

impl EngineState {
    pub fn new(mode: impl Into<String>, provider: impl Into<String>, connection: ConnectionState) -> Self {
        Self {
            mode: mode.into(),
            provider: provider.into(),
            started_at: Utc::now(),
            counters: Counters::default(),
            connection: Mutex::new(connection),
            last_event_at: Mutex::new(None),
            last_slot: AtomicU64::new(0),
        }
    }

    pub fn set_connection(&self, c: ConnectionState) {
        *self.connection.lock().expect("poisoned") = c;
    }

    pub fn connection(&self) -> ConnectionState {
        *self.connection.lock().expect("poisoned")
    }

    pub fn observe(&self, slot: u64) {
        *self.last_event_at.lock().expect("poisoned") = Some(Utc::now());
        self.last_slot.fetch_max(slot, Relaxed);
    }

    pub fn snapshot(&self) -> EngineStatus {
        let slot = self.last_slot.load(Relaxed);
        EngineStatus {
            mode: self.mode.clone(),
            provider: self.provider.clone(),
            connection: self.connection(),
            started_at: self.started_at,
            uptime_secs: (Utc::now() - self.started_at).num_seconds(),
            last_event_at: *self.last_event_at.lock().expect("poisoned"),
            last_slot: (slot > 0).then_some(slot),
            counters: self.counters.snapshot(),
            paper_trading_only: true,
            live_trading_enabled: false,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub engine: Arc<EngineState>,
    pub events: broadcast::Sender<WsMessage>,
}

impl AppState {
    pub fn new(pool: PgPool, config: Arc<Config>, engine: Arc<EngineState>) -> Self {
        let (events, _) = broadcast::channel(1024);
        Self { pool, config, engine, events }
    }

    /// Broadcast to dashboard clients; having no clients is not an error.
    pub fn publish(&self, msg: WsMessage) {
        let _ = self.events.send(msg);
    }
}
