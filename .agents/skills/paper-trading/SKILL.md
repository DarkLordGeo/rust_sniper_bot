---
name: paper-trading
description: Design constraints for the Phase 4 strategy and paper execution engines. Use before writing anything under backend/src/strategy or backend/src/execution.
---
- Simulation only. No keypairs, signing or RPC send methods anywhere in the codebase.
- Strategies consume domain events (TokenDetected, RiskAssessed, PriceUpdated) and emit paper orders; they never import `ingestion`.
- Fills use curve math (`protocol::bonding_curve::tokens_out_for_sol` / `sol_out_for_tokens`) on the state *after* the configured execution delay, plus slippage, the trade fee (bps, tiered in reality), the network fee and random failures (`SimulationConfig`). Never fill at the displayed price.
- Persist every attempt in `paper_trades` (failed ones too) and keep positions consistent in one DB transaction. One active position per mint is enforced by a partial unique index.
- Report P&L net of all fees. Never present simulated results as expected real profitability.
