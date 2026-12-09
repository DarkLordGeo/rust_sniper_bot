//! Typed domain models shared by the pipeline, storage and API layers.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::protocol::bonding_curve::{market_cap_lamports, progress_pct, spot_price_sol};
use crate::protocol::constants::LAMPORTS_PER_SOL;

/// Where an event came from. Persisted on every token and event row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum EventSource {
    Demo,
    Live,
    Replay,
}

impl EventSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Demo => "demo",
            Self::Live => "live",
            Self::Replay => "replay",
        }
    }
}

/// A token row with its latest risk summary (joined).
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TokenRow {
    pub mint: String,
    pub name: String,
    pub symbol: String,
    pub uri: String,
    pub creator: String,
    pub deployer: String,
    pub bonding_curve: String,
    pub token_program: Option<String>,
    pub quote_mint: Option<String>,
    pub create_signature: String,
    pub create_slot: i64,
    pub created_at: DateTime<Utc>,
    pub detected_at: DateTime<Utc>,
    pub initial_real_token_reserves: i64,
    pub token_total_supply: i64,
    pub virtual_token_reserves: i64,
    pub virtual_sol_reserves: i64,
    pub real_token_reserves: i64,
    pub real_sol_reserves: i64,
    pub curve_complete: bool,
    pub is_mayhem_mode: Option<bool>,
    pub is_holder_reward: Option<bool>,
    pub mint_authority: Option<String>,
    pub freeze_authority: Option<String>,
    pub authorities_checked_at: Option<DateTime<Utc>>,
    pub source: String,
    pub risk_score: Option<i16>,
    pub risk_verdict: Option<String>,
    pub risk_confidence: Option<f32>,
}

/// API view: row plus derived market metrics. Derived values are `None` when
/// they cannot be computed (never defaulted to 0).
#[derive(Debug, Clone, Serialize)]
pub struct TokenView {
    #[serde(flatten)]
    pub row: TokenRow,
    pub price_sol: Option<f64>,
    pub market_cap_sol: Option<f64>,
    pub progress_pct: Option<f64>,
    /// Real SOL deposited into the curve (liquidity proxy). `None` for
    /// non-SOL quote mints, whose reserves are in other units.
    pub liquidity_sol: Option<f64>,
    pub sol_quoted: bool,
}

impl From<TokenRow> for TokenView {
    fn from(row: TokenRow) -> Self {
        let (vs, vt) = (row.virtual_sol_reserves as u64, row.virtual_token_reserves as u64);
        let sol_quoted = row.quote_mint.as_deref().is_none_or(|q| q == "11111111111111111111111111111111");
        Self {
            // Prices are SOL-denominated; for other quote mints we do not guess.
            price_sol: sol_quoted.then(|| spot_price_sol(vs, vt)).flatten(),
            market_cap_sol: sol_quoted
                .then(|| market_cap_lamports(vs, vt, row.token_total_supply as u64))
                .flatten()
                .map(|l| l as f64 / LAMPORTS_PER_SOL as f64),
            progress_pct: progress_pct(row.initial_real_token_reserves as u64, row.real_token_reserves as u64),
            liquidity_sol: sol_quoted.then(|| row.real_sol_reserves as f64 / LAMPORTS_PER_SOL as f64),
            sol_quoted,
            row,
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TokenEventRow {
    pub id: i64,
    pub mint: String,
    pub event_type: String,
    pub signature: String,
    pub slot: i64,
    pub payload: serde_json::Value,
    pub source: String,
    pub received_at: DateTime<Utc>,
}

// ----------------------------------------------------------------- risk ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    /// Data needed for the check was not available. Never treated as a pass.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiskFinding {
    pub check: String,
    pub title: String,
    pub status: CheckStatus,
    pub severity: Severity,
    pub detail: String,
    /// Risk points this finding adds to the score (0 for pass/unknown/info).
    pub points: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Reject,
    /// Not enough verified information to make a decision.
    InsufficientData,
    /// Passed every check we could run. This is NOT a safety guarantee.
    Eligible,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reject => "reject",
            Self::InsufficientData => "insufficient_data",
            Self::Eligible => "eligible",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RiskAssessment {
    pub mint: String,
    pub score: u8,
    pub verdict: Verdict,
    /// Share (0..1) of weighted checks that had data.
    pub confidence: f32,
    pub findings: Vec<RiskFinding>,
    pub missing_information: Vec<String>,
    pub rejection_reasons: Vec<String>,
    pub engine_version: String,
    pub assessed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct RiskAssessmentRow {
    pub id: i64,
    pub mint: String,
    pub score: i16,
    pub verdict: String,
    pub confidence: f32,
    pub findings: serde_json::Value,
    pub missing_information: serde_json::Value,
    pub rejection_reasons: serde_json::Value,
    pub engine_version: String,
    pub assessed_at: DateTime<Utc>,
}

// ---------------------------------------------------------- paper trading --

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PaperPositionRow {
    pub id: uuid::Uuid,
    pub mint: String,
    pub symbol: Option<String>,
    pub status: String,
    pub size_lamports: i64,
    pub token_amount: i64,
    pub entry_price_sol: Option<f64>,
    pub current_price_sol: Option<f64>,
    pub exit_price_sol: Option<f64>,
    pub take_profit_pct: Option<f64>,
    pub stop_loss_pct: Option<f64>,
    pub realized_pnl_lamports: Option<i64>,
    pub exit_reason: Option<String>,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PaperTradeRow {
    pub id: uuid::Uuid,
    pub position_id: uuid::Uuid,
    pub mint: String,
    pub side: String,
    pub status: String,
    pub requested_lamports: i64,
    pub filled_lamports: Option<i64>,
    pub token_amount: Option<i64>,
    pub quoted_price_sol: Option<f64>,
    pub fill_price_sol: Option<f64>,
    pub slippage_bps: Option<i32>,
    pub trade_fee_lamports: Option<i64>,
    pub network_fee_lamports: Option<i64>,
    pub execution_delay_ms: Option<i32>,
    pub failure_reason: Option<String>,
    pub exit_reason: Option<String>,
    pub realized_pnl_lamports: Option<i64>,
    pub simulated: bool,
    pub executed_at: DateTime<Utc>,
}

// ----------------------------------------------------------- engine/logs ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct EngineEventRow {
    pub id: i64,
    pub level: String,
    pub kind: String,
    pub message: String,
    pub details: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disabled,
    Connecting,
    Connected,
    Disconnected,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct EngineCounters {
    pub notifications: u64,
    pub tokens_detected: u64,
    pub duplicates: u64,
    pub decode_errors: u64,
    pub failed_tx_skipped: u64,
    pub truncated_logs: u64,
    pub reconnects: u64,
    pub storage_errors: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub mode: String,
    pub provider: String,
    pub connection: ConnectionState,
    pub started_at: DateTime<Utc>,
    pub uptime_secs: i64,
    pub last_event_at: Option<DateTime<Utc>>,
    pub last_slot: Option<u64>,
    pub counters: EngineCounters,
    pub paper_trading_only: bool,
    pub live_trading_enabled: bool,
}

/// Messages pushed to dashboard WebSocket clients.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum WsMessage {
    EngineStatus(EngineStatus),
    TokenDetected(TokenView),
    RiskUpdated(RiskAssessment),
    EngineLog(EngineEventRow),
    PositionUpdated(PaperPositionRow),
    TradeExecuted(PaperTradeRow),
    /// Client fell behind the broadcast buffer and should refetch via REST.
    Resync { missed: u64 },
}
