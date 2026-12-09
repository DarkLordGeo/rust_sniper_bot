# Architecture

Modular monolith: one Rust binary + PostgreSQL + a static React dashboard.

```
 Solana WS (logsSubscribe) ─┐
 Demo generator ────────────┼─► mpsc ─► Pipeline ─► dedup ─► protocol::parse_logs ─► storage (tokens, token_events)
 Replay (fixtures/tests) ───┘                                                       └► risk::assess ─► risk_assessments
                                                        broadcast ◄─────────────────────┘
 Dashboard ◄── /ws (token_detected, risk_updated, engine_status, engine_log) ◄── broadcast
 Dashboard ◄── REST /api/* ◄── storage
```

- **protocol**: pure decoders for the Pump IDL (`CreateEvent`, `BondingCurve`), PDAs and curve math.
- **ingestion**: sources emit `LogNotification`s; the pipeline counts, dedups (memory + DB
  constraints), decodes, persists atomically, assesses risk and broadcasts. Failures are counted
  and written to `engine_events`; nothing is dropped silently.
- **risk**: independent checks → findings (pass/warn/fail/unknown), score, confidence, verdict.
- **storage**: SQLx with embedded migrations, run at startup.
- **api**: read-only Axum REST plus a WebSocket fan-out of a `broadcast` channel. A lagging client
  gets `resync`.
- **strategy / execution**: Phase 4. Paper only; there is no signing code anywhere.

Decisions: no microservices (one process handles about 330 notifications/s with headroom);
runtime-checked SQL (no DB needed at build time); hand-written decoders instead of anchor-lang
or a proprietary SDK; a hash router instead of a routing library.
