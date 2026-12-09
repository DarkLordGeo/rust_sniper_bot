//! PostgreSQL persistence. Runtime-checked queries (no DB needed at build time).

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use thiserror::Error;

use crate::domain::{
    EngineEventRow, EventSource, LogLevel, PaperPositionRow, PaperTradeRow, RiskAssessment, RiskAssessmentRow,
    TokenEventRow, TokenRow,
};
use crate::protocol::events::CreateEvent;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(url)
        .await
}

#[derive(Debug, Error)]
pub enum ConversionError {
    #[error("{field} value {value} does not fit in BIGINT")]
    Overflow { field: &'static str, value: u64 },
    #[error("invalid event timestamp {0}")]
    Timestamp(i64),
}

fn i64_of(field: &'static str, value: u64) -> Result<i64, ConversionError> {
    i64::try_from(value).map_err(|_| ConversionError::Overflow { field, value })
}

/// A token ready for insertion, derived from a decoded `CreateEvent`.
#[derive(Debug, Clone)]
pub struct NewToken {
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
    pub virtual_token_reserves: i64,
    pub virtual_sol_reserves: i64,
    pub real_token_reserves: i64,
    pub token_total_supply: i64,
    pub is_mayhem_mode: Option<bool>,
    pub is_cashback_enabled: Option<bool>,
    pub is_holder_reward: Option<bool>,
    pub source: EventSource,
}

impl NewToken {
    pub fn from_event(ev: &CreateEvent, signature: &str, slot: u64, source: EventSource) -> Result<Self, ConversionError> {
        Ok(Self {
            mint: ev.mint.to_string(),
            name: ev.name.clone(),
            symbol: ev.symbol.clone(),
            uri: ev.uri.clone(),
            creator: ev.creator.to_string(),
            deployer: ev.user.to_string(),
            bonding_curve: ev.bonding_curve.to_string(),
            token_program: ev.token_program.map(|p| p.to_string()),
            quote_mint: ev.quote_mint.map(|q| q.to_string()),
            create_signature: signature.to_string(),
            create_slot: i64_of("slot", slot)?,
            created_at: DateTime::from_timestamp(ev.timestamp, 0).ok_or(ConversionError::Timestamp(ev.timestamp))?,
            virtual_token_reserves: i64_of("virtual_token_reserves", ev.virtual_token_reserves)?,
            virtual_sol_reserves: i64_of("virtual_sol_reserves", ev.virtual_sol_reserves)?,
            real_token_reserves: i64_of("real_token_reserves", ev.real_token_reserves)?,
            token_total_supply: i64_of("token_total_supply", ev.token_total_supply)?,
            is_mayhem_mode: ev.is_mayhem_mode,
            is_cashback_enabled: ev.is_cashback_enabled,
            is_holder_reward: ev.is_holder_reward,
            source,
        })
    }
}

/// Insert a newly detected token and its `create` event atomically.
/// Returns `false` if the mint already exists (duplicate delivery).
pub async fn insert_new_token(pool: &PgPool, t: &NewToken, payload: &serde_json::Value) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let inserted: Option<String> = sqlx::query_scalar(
        r#"INSERT INTO tokens (
               mint, name, symbol, uri, creator, deployer, bonding_curve, token_program, quote_mint,
               create_signature, create_slot, created_at,
               initial_virtual_token_reserves, initial_virtual_sol_reserves, initial_real_token_reserves,
               token_total_supply, virtual_token_reserves, virtual_sol_reserves, real_token_reserves,
               is_mayhem_mode, is_cashback_enabled, is_holder_reward, source)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$13,$14,$15,$17,$18,$19,$20)
           ON CONFLICT (mint) DO NOTHING
           RETURNING mint"#,
    )
    .bind(&t.mint)
    .bind(&t.name)
    .bind(&t.symbol)
    .bind(&t.uri)
    .bind(&t.creator)
    .bind(&t.deployer)
    .bind(&t.bonding_curve)
    .bind(&t.token_program)
    .bind(&t.quote_mint)
    .bind(&t.create_signature)
    .bind(t.create_slot)
    .bind(t.created_at)
    .bind(t.virtual_token_reserves)
    .bind(t.virtual_sol_reserves)
    .bind(t.real_token_reserves)
    .bind(t.token_total_supply)
    .bind(t.is_mayhem_mode)
    .bind(t.is_cashback_enabled)
    .bind(t.is_holder_reward)
    .bind(t.source.as_str())
    .fetch_optional(&mut *tx)
    .await?;

    if inserted.is_none() {
        tx.rollback().await?;
        return Ok(false);
    }

    sqlx::query(
        r#"INSERT INTO token_events (mint, event_type, signature, slot, payload, source)
           VALUES ($1, 'create', $2, $3, $4, $5)
           ON CONFLICT ON CONSTRAINT token_events_dedup DO NOTHING"#,
    )
    .bind(&t.mint)
    .bind(&t.create_signature)
    .bind(t.create_slot)
    .bind(payload)
    .bind(t.source.as_str())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn insert_risk_assessment(pool: &PgPool, a: &RiskAssessment) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        r#"INSERT INTO risk_assessments
             (mint, score, verdict, confidence, findings, missing_information, rejection_reasons, engine_version, assessed_at)
           VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id"#,
    )
    .bind(&a.mint)
    .bind(a.score as i16)
    .bind(a.verdict.as_str())
    .bind(a.confidence)
    .bind(sqlx::types::Json(&a.findings))
    .bind(sqlx::types::Json(&a.missing_information))
    .bind(sqlx::types::Json(&a.rejection_reasons))
    .bind(&a.engine_version)
    .bind(a.assessed_at)
    .fetch_one(pool)
    .await
}

pub async fn insert_engine_event(
    pool: &PgPool,
    level: LogLevel,
    kind: &str,
    message: &str,
    details: serde_json::Value,
) -> Result<EngineEventRow, sqlx::Error> {
    sqlx::query_as(
        r#"INSERT INTO engine_events (level, kind, message, details) VALUES ($1,$2,$3,$4)
           RETURNING id, level, kind, message, details, created_at"#,
    )
    .bind(level.as_str())
    .bind(kind)
    .bind(message)
    .bind(details)
    .fetch_one(pool)
    .await
}

const TOKEN_SELECT: &str = r#"
    SELECT t.mint, t.name, t.symbol, t.uri, t.creator, t.deployer, t.bonding_curve, t.token_program,
           t.quote_mint, t.create_signature, t.create_slot, t.created_at, t.detected_at,
           t.initial_real_token_reserves, t.token_total_supply, t.virtual_token_reserves,
           t.virtual_sol_reserves, t.real_token_reserves, t.real_sol_reserves, t.curve_complete,
           t.is_mayhem_mode, t.is_holder_reward, t.mint_authority, t.freeze_authority,
           t.authorities_checked_at, t.source,
           r.score AS risk_score, r.verdict AS risk_verdict, r.confidence AS risk_confidence
    FROM tokens t
    LEFT JOIN LATERAL (
        SELECT score, verdict, confidence FROM risk_assessments ra
        WHERE ra.mint = t.mint ORDER BY ra.assessed_at DESC, ra.id DESC LIMIT 1
    ) r ON true"#;

pub async fn list_tokens(pool: &PgPool, limit: i64, verdict: Option<&str>) -> Result<Vec<TokenRow>, sqlx::Error> {
    let sql = format!(
        "{TOKEN_SELECT} WHERE ($2::text IS NULL OR r.verdict = $2) ORDER BY t.detected_at DESC, t.mint LIMIT $1"
    );
    sqlx::query_as(&sql).bind(limit).bind(verdict).fetch_all(pool).await
}

pub async fn get_token(pool: &PgPool, mint: &str) -> Result<Option<TokenRow>, sqlx::Error> {
    let sql = format!("{TOKEN_SELECT} WHERE t.mint = $1");
    sqlx::query_as(&sql).bind(mint).fetch_optional(pool).await
}

pub async fn token_events(pool: &PgPool, mint: &str, limit: i64) -> Result<Vec<TokenEventRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT id, mint, event_type, signature, slot, payload, source, received_at
           FROM token_events WHERE mint = $1 ORDER BY received_at DESC, id DESC LIMIT $2"#,
    )
    .bind(mint)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn latest_risk(pool: &PgPool, mint: &str) -> Result<Option<RiskAssessmentRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT id, mint, score, verdict, confidence, findings, missing_information, rejection_reasons,
                  engine_version, assessed_at
           FROM risk_assessments WHERE mint = $1 ORDER BY assessed_at DESC, id DESC LIMIT 1"#,
    )
    .bind(mint)
    .fetch_optional(pool)
    .await
}

pub async fn list_positions(pool: &PgPool, limit: i64) -> Result<Vec<PaperPositionRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT p.id, p.mint, t.symbol, p.status, p.size_lamports, p.token_amount, p.entry_price_sol,
                  p.current_price_sol, p.exit_price_sol, p.take_profit_pct, p.stop_loss_pct,
                  p.realized_pnl_lamports, p.exit_reason, p.opened_at, p.closed_at
           FROM paper_positions p LEFT JOIN tokens t ON t.mint = p.mint
           ORDER BY p.opened_at DESC LIMIT $1"#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn list_trades(pool: &PgPool, limit: i64) -> Result<Vec<PaperTradeRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT id, position_id, mint, side, status, requested_lamports, filled_lamports, token_amount,
                  quoted_price_sol, fill_price_sol, slippage_bps, trade_fee_lamports, network_fee_lamports,
                  execution_delay_ms, failure_reason, exit_reason, realized_pnl_lamports, simulated, executed_at
           FROM paper_trades ORDER BY executed_at DESC LIMIT $1"#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn list_engine_events(pool: &PgPool, limit: i64, min_level: Option<&str>) -> Result<Vec<EngineEventRow>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT id, level, kind, message, details, created_at FROM engine_events
           WHERE ($2::text IS NULL OR level = ANY(
               CASE $2 WHEN 'error' THEN ARRAY['error']
                       WHEN 'warn'  THEN ARRAY['warn','error']
                       WHEN 'info'  THEN ARRAY['info','warn','error']
                       ELSE ARRAY['debug','info','warn','error'] END))
           ORDER BY created_at DESC, id DESC LIMIT $1"#,
    )
    .bind(limit)
    .bind(min_level)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DbStatistics {
    pub tokens_detected: i64,
    pub tokens_last_hour: i64,
    pub tokens_rejected: i64,
    pub tokens_insufficient_data: i64,
    pub tokens_eligible: i64,
    pub tokens_unassessed: i64,
    pub active_positions: i64,
    pub closed_positions: i64,
    pub realized_pnl_lamports: i64,
    pub open_cost_basis_lamports: i64,
    pub trades_total: i64,
    pub trades_failed: i64,
    pub fees_paid_lamports: i64,
}

pub async fn statistics(pool: &PgPool) -> Result<DbStatistics, sqlx::Error> {
    sqlx::query_as(
        r#"WITH latest AS (
               SELECT DISTINCT ON (mint) mint, verdict FROM risk_assessments
               ORDER BY mint, assessed_at DESC, id DESC
           )
           SELECT
             (SELECT count(*) FROM tokens) AS tokens_detected,
             (SELECT count(*) FROM tokens WHERE detected_at > now() - interval '1 hour') AS tokens_last_hour,
             (SELECT count(*) FROM latest WHERE verdict = 'reject') AS tokens_rejected,
             (SELECT count(*) FROM latest WHERE verdict = 'insufficient_data') AS tokens_insufficient_data,
             (SELECT count(*) FROM latest WHERE verdict = 'eligible') AS tokens_eligible,
             (SELECT count(*) FROM tokens t WHERE NOT EXISTS (SELECT 1 FROM latest l WHERE l.mint = t.mint)) AS tokens_unassessed,
             (SELECT count(*) FROM paper_positions WHERE status IN ('opening','open','closing')) AS active_positions,
             (SELECT count(*) FROM paper_positions WHERE status = 'closed') AS closed_positions,
             (SELECT COALESCE(sum(realized_pnl_lamports), 0)::bigint FROM paper_positions WHERE status = 'closed') AS realized_pnl_lamports,
             (SELECT COALESCE(sum(size_lamports), 0)::bigint FROM paper_positions WHERE status IN ('opening','open','closing')) AS open_cost_basis_lamports,
             (SELECT count(*) FROM paper_trades) AS trades_total,
             (SELECT count(*) FROM paper_trades WHERE status = 'failed') AS trades_failed,
             (SELECT COALESCE(sum(COALESCE(trade_fee_lamports,0) + COALESCE(network_fee_lamports,0)), 0)::bigint FROM paper_trades) AS fees_paid_lamports"#,
    )
    .fetch_one(pool)
    .await
}

/// Launches by this creator seen in the last 24h (including the current one).
pub async fn creator_launches_24h(pool: &PgPool, creator: &str) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM tokens WHERE creator = $1 AND detected_at > now() - interval '24 hours'")
        .bind(creator)
        .fetch_one(pool)
        .await
}

pub async fn ping(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(pool).await.map(|_| ())
}
