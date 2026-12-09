---
name: solana-ingestion
description: How Pump.fun events enter the system (logsSubscribe, demo, replay) and how to add a new source or launchpad. Use when touching backend/src/ingestion.
---
- Sources only produce `IngestMsg` (`LogNotification` or `Connection` state) on an mpsc channel. They never touch the DB, risk or strategy.
- Live: JSON-RPC `logsSubscribe` with `mentions: [PUMP_PROGRAM_ID]`, `confirmed` commitment. Expect ~300 notifications/s; most are trades and failed txs (skipped, counted).
- Reconnect: `Backoff` (500ms→30s, jitter, reset after a healthy session). Stale detection: no frame for 60s → reconnect. Pings every 20s.
- Dedup: in-memory `SignatureDedup` (100k) + DB unique constraints (`tokens.mint`, `token_events(signature,event_type,mint)`). Both are tested (`tests/pipeline_db.rs`).
- Reconnect gaps are NOT backfilled yet: logsSubscribe has no replay. Backfill via `getSignaturesForAddress` is a known TODO.
- New fixtures: capture real txs with `getTransaction` (`maxSupportedTransactionVersion: 1`) into `backend/fixtures/mainnet_create_*.json`; tests pick them up automatically.
- Yellowstone gRPC is the planned low-latency adapter (AGPL-3.0: use as a service/client only; do not copy server code).
