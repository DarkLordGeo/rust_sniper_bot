# AGENTS.md: Solana Sniper

Pump.fun launch detection → risk analysis → **paper** trading → dashboard.
Rust backend (`backend/`), React dashboard (`frontend/`), PostgreSQL.

## Hard rules
- **No live trading.** No private keys, no signing, no `sendTransaction`. Any change that adds
  one needs a separately reviewed, explicitly approved design. `paper_trades.simulated` is
  `CHECK (simulated)`; never relax it.
- **No invented data.** Unknown values are `None`/`NULL` and render as "—" or "unknown". Never
  default a missing value to 0, and never mark a token safe because no risk was found.
- **No unverified protocol assumptions.** Layouts, discriminators and PDAs come from the official
  IDL (`pump-fun/pump-public-docs/idl/pump.json`) and are pinned by tests
  (`protocol::constants` tests, `tests/mainnet_fixtures.rs`). Update both together.
- Secrets live only in `.env` (gitignored). `config::Secret` redacts them; `/api/settings` never
  includes them; `ingestion::live::redact` scrubs `api-key=` from errors.
- Never silently drop events: count them (`state::Counters`) and log them (`engine_events`).

## Layout
`protocol/` pure decoding (no I/O) · `ingestion/` sources → `pipeline` (dedup, persist, risk,
broadcast) · `risk/` pure checks · `storage/` SQL · `api/` Axum REST + `/ws` ·
`strategy/`, `execution/` are Phase 4 · `domain/` shared types.

## Commands
```bash
docker compose up -d --wait                       # Postgres on 127.0.0.1:5434
cd backend && cargo run                           # API on 127.0.0.1:8787 (reads ../.env)
cd backend && cargo test                          # needs DATABASE_URL (sqlx::test makes temp DBs)
cd backend && cargo clippy --all-targets -- -D warnings   # clippy not installed on the dev box yet
cd frontend && npm run dev                        # http://127.0.0.1:5173 (proxies /api, /ws)
cd frontend && npm run typecheck && npm test && npm run build
```

## Toolchain constraints
rustc 1.93 (no rustup): sqlx is pinned to 0.8 (0.9 needs 1.94). Do **not** add
`pump-rust-client`: proprietary licence ("All rights reserved"), and it needs rustc ≥ 1.97.
`Cargo.lock` and `package-lock.json` are committed and pin every version.

## Skills
Project skills live in `.agents/skills/`. Read the relevant one before changing an area:
`rust-backend`, `solana-ingestion`, `pumpfun-protocol`, `risk-engine`, `paper-trading`,
`dashboard`, `security-testing`.
