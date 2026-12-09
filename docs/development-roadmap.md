# Roadmap

- [x] **Phase 1: Foundation.** Repo, Rust backend, Postgres + migrations, config, logging, health, dashboard.
- [x] **Phase 2a: Ingestion.** logsSubscribe (Helius or any RPC), CreateEvent decoding, dedup, reconnect/backoff, demo + replay. Verified on mainnet.
- [~] **Phase 3: Risk.** Engine and event-based checks done. Next: RPC enrichment (mint authorities, Token-2022 extensions, largest holders), with retries and rate limits.
- [ ] **Phase 2b: Market data.** Decode `TradeEvent`/`CompleteEvent` for curve updates, price series and migration; price chart.
- [ ] **Phase 4: Paper trading.** One configurable strategy; simulated fills on curve math with delay, slippage, tiered fees, network fees and failures; positions and P&L.
- [ ] **Phase 5:** backfill after reconnect (`getSignaturesForAddress`), Yellowstone gRPC adapter, DexScreener for migrated tokens, more launchpads (PumpSwap, LaunchLab, LetsBonk).

Live trading is out of scope until a separate, explicitly approved review.
