//! The processing pipeline: dedup → decode → persist → risk → broadcast.
//! Failures are counted, logged to `engine_events` and never silently dropped;
//! one bad event never stops the pipeline.

use serde_json::json;
use tokio::sync::mpsc;

use super::dedup::SignatureDedup;
use super::{IngestMsg, LogNotification};
use crate::domain::{ConnectionState, LogLevel, TokenView, WsMessage};
use crate::protocol::events::{CreateEvent, parse_logs};
use crate::risk::{self, TokenFacts};
use crate::state::{AppState, Counters};
use crate::storage::{self, NewToken};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub created: usize,
    pub duplicates: usize,
    pub decode_errors: usize,
    pub storage_errors: usize,
    pub skipped_failed_tx: bool,
}

pub struct Pipeline {
    state: AppState,
    dedup: SignatureDedup,
}

impl Pipeline {
    pub fn new(state: AppState) -> Self {
        Self { state, dedup: SignatureDedup::new(100_000) }
    }

    pub async fn run(mut self, mut rx: mpsc::Receiver<IngestMsg>) {
        while let Some(msg) = rx.recv().await {
            match msg {
                IngestMsg::Notification(n) => {
                    self.process(n).await;
                }
                IngestMsg::Connection { state, detail } => self.on_connection(state, detail).await,
            }
        }
        tracing::info!("pipeline stopped: all sources closed");
    }

    async fn on_connection(&self, conn: ConnectionState, detail: String) {
        let previous = self.state.engine.connection();
        self.state.engine.set_connection(conn);
        let level = match conn {
            ConnectionState::Disconnected => {
                Counters::inc(&self.state.engine.counters.reconnects);
                LogLevel::Warn
            }
            _ => LogLevel::Info,
        };
        if previous != conn || conn == ConnectionState::Disconnected {
            self.record(level, "connection", &format!("{}: {detail}", format!("{conn:?}").to_lowercase()), json!({ "state": conn })).await;
        }
        self.state.publish(WsMessage::EngineStatus(self.state.engine.snapshot()));
    }

    pub async fn process(&mut self, n: LogNotification) -> Outcome {
        let c = &self.state.engine.counters;
        let mut out = Outcome::default();
        Counters::inc(&c.notifications);
        self.state.engine.observe(n.slot);

        if n.failed {
            // Failed transactions are delivered by logsSubscribe but changed nothing on-chain.
            Counters::inc(&c.failed_tx_skipped);
            out.skipped_failed_tx = true;
            return out;
        }
        if !self.dedup.insert(&n.signature) {
            Counters::inc(&c.duplicates);
            out.duplicates += 1;
            return out;
        }

        let parsed = parse_logs(&n.logs);
        if parsed.truncated {
            Counters::inc(&c.truncated_logs);
            self.record(LogLevel::Warn, "logs_truncated", "RPC truncated transaction logs; events may be missing",
                json!({ "signature": n.signature, "slot": n.slot })).await;
        }
        for err in &parsed.decode_errors {
            Counters::inc(&c.decode_errors);
            out.decode_errors += 1;
            self.record(LogLevel::Warn, "decode_error", &format!("failed to decode Pump event: {err}"),
                json!({ "signature": n.signature, "slot": n.slot, "source": n.source })).await;
        }
        for ev in parsed.creates {
            self.handle_create(&n, ev, &mut out).await;
        }
        out
    }

    async fn handle_create(&self, n: &LogNotification, ev: CreateEvent, out: &mut Outcome) {
        let c = &self.state.engine.counters;
        let pool = &self.state.pool;
        let token = match NewToken::from_event(&ev, &n.signature, n.slot, n.source) {
            Ok(t) => t,
            Err(e) => {
                Counters::inc(&c.decode_errors);
                out.decode_errors += 1;
                self.record(LogLevel::Warn, "decode_error", &format!("create event rejected: {e}"),
                    json!({ "signature": n.signature, "mint": ev.mint.to_string() })).await;
                return;
            }
        };

        match storage::insert_new_token(pool, &token, &ev.to_json()).await {
            Ok(true) => {}
            Ok(false) => {
                Counters::inc(&c.duplicates);
                out.duplicates += 1;
                return;
            }
            Err(e) => {
                self.storage_error("insert token", &e, out);
                return;
            }
        }
        Counters::inc(&c.tokens_detected);
        out.created += 1;

        let recent = match storage::creator_launches_24h(pool, &token.creator).await {
            Ok(n) => n,
            Err(e) => {
                self.storage_error("creator history", &e, out);
                0
            }
        };
        let facts = TokenFacts {
            event: &ev,
            authorities: None, // Phase 3: mint account via RPC
            holders: None,     // Phase 3: getTokenLargestAccounts
            // We only see launches since the engine started, so a low count is
            // not evidence of a clean creator: only report counts >= 2.
            creator_recent_launches: (recent >= 2).then_some(recent as u32),
        };
        let assessment = risk::assess(&facts, &self.state.config.risk);
        if let Err(e) = storage::insert_risk_assessment(pool, &assessment).await {
            self.storage_error("insert risk assessment", &e, out);
        }

        match storage::get_token(pool, &token.mint).await {
            Ok(Some(row)) => self.state.publish(WsMessage::TokenDetected(TokenView::from(row))),
            Ok(None) => tracing::error!(mint = %token.mint, "token vanished after insert"),
            Err(e) => self.storage_error("reload token", &e, out),
        }
        tracing::info!(mint = %token.mint, symbol = %token.symbol, verdict = assessment.verdict.as_str(),
            score = assessment.score, source = token.source.as_str(), "token detected");
        self.state.publish(WsMessage::RiskUpdated(assessment));
    }

    fn storage_error(&self, what: &str, e: &sqlx::Error, out: &mut Outcome) {
        Counters::inc(&self.state.engine.counters.storage_errors);
        out.storage_errors += 1;
        tracing::error!(error = %e, "storage error: {what}");
    }

    /// Persist an engine log line and push it to dashboards (best effort).
    pub async fn record(&self, level: LogLevel, kind: &str, message: &str, details: serde_json::Value) {
        match level {
            LogLevel::Error => tracing::error!(kind, %details, "{message}"),
            LogLevel::Warn => tracing::warn!(kind, %details, "{message}"),
            _ => tracing::info!(kind, %details, "{message}"),
        }
        match storage::insert_engine_event(&self.state.pool, level, kind, message, details).await {
            Ok(row) => self.state.publish(WsMessage::EngineLog(row)),
            Err(e) => {
                Counters::inc(&self.state.engine.counters.storage_errors);
                tracing::error!(error = %e, "failed to persist engine event");
            }
        }
    }
}
