//! Strategy engine (Phase 4). Strategies will consume domain events (token
//! detected, risk assessed, price updated) and emit paper orders. They must
//! never depend on the ingestion layer. Parameters live in
//! `config::StrategyConfig` and are already exposed via `/api/settings`.
