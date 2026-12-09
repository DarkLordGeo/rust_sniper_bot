//! Environment-based configuration. Secrets are wrapped so they can never be
//! printed through `Debug`, logs, or the `/api/settings` endpoint.

use std::{fmt, net::SocketAddr, str::FromStr};

use anyhow::{Context, Result, bail};
use serde::Serialize;

#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IngestionMode {
    /// Deterministic synthetic Pump.fun events. No network, no API key.
    Demo,
    /// Solana WebSocket `logsSubscribe` on the Pump program.
    Live,
    /// API only; no ingestion.
    Off,
}

impl FromStr for IngestionMode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "demo" => Ok(Self::Demo),
            "live" => Ok(Self::Live),
            "off" => Ok(Self::Off),
            other => bail!("INGESTION_MODE must be demo|live|off, got {other:?}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Pretty,
    Json,
}

#[derive(Debug, Clone)]
pub struct LiveConfig {
    /// Full WebSocket URL (may embed an API key, hence `Secret`).
    pub ws_url: Secret,
    /// Human-readable provider label shown in the dashboard (no secrets).
    pub provider: String,
    pub commitment: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DemoConfig {
    pub interval_ms: u64,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RiskConfig {
    /// Tokens scoring above this are rejected (0 = no risk found, 100 = max).
    pub max_score: u8,
    /// Below this share of known checks the verdict is `insufficient_data`.
    pub min_confidence: f32,
}

/// Paper-execution assumptions. Shown in the dashboard; used from Phase 4.
#[derive(Debug, Clone, Serialize)]
pub struct SimulationConfig {
    pub starting_balance_sol: f64,
    /// Total trade fee in bps. Pump.fun fees are tiered by market cap via the
    /// pump_fees `FeeConfig` account; this flat value is an approximation.
    pub trade_fee_bps: u64,
    pub slippage_bps: u64,
    pub network_fee_lamports: u64,
    pub execution_delay_ms: u64,
    pub failure_rate: f64,
}

/// Strategy parameters. Shown in the dashboard; not executed until Phase 4.
#[derive(Debug, Clone, Serialize)]
pub struct StrategyConfig {
    pub enabled: bool,
    pub position_size_sol: f64,
    pub max_concurrent_positions: u32,
    pub take_profit_pct: f64,
    pub stop_loss_pct: f64,
    pub max_hold_secs: u64,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: Secret,
    pub bind_addr: SocketAddr,
    pub log_format: LogFormat,
    pub ingestion_mode: IngestionMode,
    pub live: Option<LiveConfig>,
    pub demo: DemoConfig,
    pub risk: RiskConfig,
    pub simulation: SimulationConfig,
    pub strategy: StrategyConfig,
}

fn env_opt(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

fn env_parse<T: FromStr>(key: &str, default: T) -> Result<T>
where
    T::Err: fmt::Display,
{
    match env_opt(key) {
        None => Ok(default),
        Some(v) => v.trim().parse().map_err(|e| anyhow::anyhow!("invalid {key}={v:?}: {e}")),
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let database_url = env_opt("DATABASE_URL").context("DATABASE_URL is required")?;
        let ingestion_mode: IngestionMode = env_parse("INGESTION_MODE", IngestionMode::Demo)?;

        // Live provider: explicit SOLANA_WS_URL wins, else Helius from its key.
        let live = match (env_opt("SOLANA_WS_URL"), env_opt("HELIUS_API_KEY")) {
            (Some(url), _) => Some(LiveConfig {
                provider: provider_label(&url),
                ws_url: Secret(url),
                commitment: env_parse("SOLANA_COMMITMENT", "confirmed".to_string())?,
            }),
            (None, Some(key)) => Some(LiveConfig {
                ws_url: Secret(format!("wss://mainnet.helius-rpc.com/?api-key={key}")),
                provider: "helius".into(),
                commitment: env_parse("SOLANA_COMMITMENT", "confirmed".to_string())?,
            }),
            (None, None) => None,
        };
        if ingestion_mode == IngestionMode::Live && live.is_none() {
            bail!("INGESTION_MODE=live needs HELIUS_API_KEY or SOLANA_WS_URL (use INGESTION_MODE=demo offline)");
        }

        let risk = RiskConfig {
            max_score: env_parse("RISK_MAX_SCORE", 40u8)?,
            min_confidence: env_parse("RISK_MIN_CONFIDENCE", 0.7f32)?,
        };
        if !(0.0..=1.0).contains(&risk.min_confidence) || risk.max_score > 100 {
            bail!("RISK_MIN_CONFIDENCE must be 0..1 and RISK_MAX_SCORE 0..100");
        }
        let simulation = SimulationConfig {
            starting_balance_sol: env_parse("SIM_STARTING_BALANCE_SOL", 10.0)?,
            trade_fee_bps: env_parse("SIM_TRADE_FEE_BPS", 125)?,
            slippage_bps: env_parse("SIM_SLIPPAGE_BPS", 300)?,
            network_fee_lamports: env_parse("SIM_NETWORK_FEE_LAMPORTS", 105_000)?,
            execution_delay_ms: env_parse("SIM_EXECUTION_DELAY_MS", 400)?,
            failure_rate: env_parse("SIM_FAILURE_RATE", 0.05)?,
        };
        if !(0.0..=1.0).contains(&simulation.failure_rate) {
            bail!("SIM_FAILURE_RATE must be within 0..1");
        }

        Ok(Self {
            database_url: Secret(database_url),
            bind_addr: env_parse("BIND_ADDR", SocketAddr::from(([127, 0, 0, 1], 8787)))?,
            log_format: match env_opt("LOG_FORMAT").as_deref() {
                Some("json") => LogFormat::Json,
                _ => LogFormat::Pretty,
            },
            ingestion_mode,
            live,
            demo: DemoConfig {
                interval_ms: env_parse("DEMO_INTERVAL_MS", 2500)?.max(100),
                seed: env_opt("DEMO_SEED").map(|s| s.parse()).transpose().context("DEMO_SEED")?,
            },
            risk,
            simulation,
            strategy: StrategyConfig {
                enabled: false, // Phase 4
                position_size_sol: env_parse("STRATEGY_POSITION_SIZE_SOL", 0.1)?,
                max_concurrent_positions: env_parse("STRATEGY_MAX_CONCURRENT", 3)?,
                take_profit_pct: env_parse("STRATEGY_TAKE_PROFIT_PCT", 50.0)?,
                stop_loss_pct: env_parse("STRATEGY_STOP_LOSS_PCT", 20.0)?,
                max_hold_secs: env_parse("STRATEGY_MAX_HOLD_SECS", 600)?,
            },
        })
    }

    /// Defaults for tests and tools: demo mode, no live provider.
    pub fn for_tests(database_url: &str) -> Self {
        Self {
            database_url: Secret(database_url.to_string()),
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            log_format: LogFormat::Pretty,
            ingestion_mode: IngestionMode::Demo,
            live: None,
            demo: DemoConfig { interval_ms: 1000, seed: Some(1) },
            risk: RiskConfig { max_score: 40, min_confidence: 0.7 },
            simulation: SimulationConfig {
                starting_balance_sol: 10.0, trade_fee_bps: 125, slippage_bps: 300,
                network_fee_lamports: 105_000, execution_delay_ms: 400, failure_rate: 0.05,
            },
            strategy: StrategyConfig {
                enabled: false, position_size_sol: 0.1, max_concurrent_positions: 3,
                take_profit_pct: 50.0, stop_loss_pct: 20.0, max_hold_secs: 600,
            },
        }
    }

    /// Settings view for the dashboard: never includes secrets.
    pub fn public_view(&self) -> serde_json::Value {
        serde_json::json!({
            "paper_trading_only": true,
            "live_trading_enabled": false,
            "ingestion": {
                "mode": self.ingestion_mode,
                "provider": self.provider_label(),
                "commitment": self.live.as_ref().map(|l| l.commitment.clone()),
                "demo": self.demo,
            },
            "risk": self.risk,
            "simulation": { "active": false, "params": self.simulation },
            "strategy": { "active": self.strategy.enabled, "params": self.strategy },
        })
    }

    pub fn provider_label(&self) -> String {
        match self.ingestion_mode {
            IngestionMode::Demo => "demo-generator".into(),
            IngestionMode::Off => "none".into(),
            IngestionMode::Live => self.live.as_ref().map_or("unknown".into(), |l| l.provider.clone()),
        }
    }
}

/// Host-only label for a custom WebSocket URL, so query-string keys never leak.
fn provider_label(url: &str) -> String {
    let without_scheme = url.split("://").nth(1).unwrap_or(url);
    let host = without_scheme.split(['/', '?', '@']).next().unwrap_or("custom");
    if host.contains("helius") { "helius".into() } else { host.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_debug_is_redacted() {
        let s = Secret("wss://x/?api-key=abc".into());
        assert_eq!(format!("{s:?}"), "Secret(***)");
    }

    #[test]
    fn provider_label_strips_query_and_path() {
        assert_eq!(provider_label("wss://api.mainnet-beta.solana.com"), "api.mainnet-beta.solana.com");
        assert_eq!(provider_label("wss://mainnet.helius-rpc.com/?api-key=SECRET"), "helius");
        assert_eq!(provider_label("wss://rpc.example.org/abc?token=SECRET"), "rpc.example.org");
    }

    #[test]
    fn ingestion_mode_parses() {
        assert_eq!("LIVE".parse::<IngestionMode>().unwrap(), IngestionMode::Live);
        assert!("mainnet".parse::<IngestionMode>().is_err());
    }
}
