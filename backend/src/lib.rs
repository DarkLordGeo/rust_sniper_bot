//! Solana Sniper: Pump.fun launch detection, risk analysis and PAPER trading.
//! There is deliberately no code path that signs or sends transactions.

pub mod api;
pub mod config;
pub mod domain;
pub mod execution;
pub mod ingestion;
pub mod protocol;
pub mod risk;
pub mod state;
pub mod storage;
pub mod strategy;
pub mod telemetry;
