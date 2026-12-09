# Solana Sniper: Pump.fun launch detector & paper-trading terminal

Detects new Pump.fun tokens in real time, decodes them from the official IDL, scores their risk and
shows everything in a dark trading dashboard. **Paper trading only: no wallets, no keys, no
transactions.**

## Quick start (offline demo, no API key)
Requires Docker, Rust ≥ 1.89, Node ≥ 22.12.
```bash
cp .env.example .env        # then set your own POSTGRES_PASSWORD (both lines)
./scripts/dev.sh            # Postgres + backend (:8787) + dashboard (:5173)
```
Or by hand, in two terminals: `docker compose up -d --wait && cd backend && cargo run`, then
`cd frontend && npm install && npm run dev`, and open http://127.0.0.1:5173.

## Real mainnet data
In `.env` set `INGESTION_MODE=live` and either `HELIUS_API_KEY=...` or
`SOLANA_WS_URL=wss://api.mainnet-beta.solana.com` (public, rate limited), then restart the backend.

## Tests
```bash
cd backend && cargo test          # needs Postgres up (DATABASE_URL from .env)
cd frontend && npm run typecheck && npm test && npm run build
```

## API
`GET /health`, `/api/tokens[?verdict=&limit=]`, `/api/tokens/{mint}`, `/api/positions`, `/api/trades`,
`/api/statistics`, `/api/settings`, `/api/engine/status`, `/api/engine/events[?level=]`, WebSocket `/ws`.

Docs: [architecture](docs/architecture.md) · [protocol research](docs/protocol-research.md) ·
[risk model](docs/risk-model.md) · [roadmap](docs/development-roadmap.md) · agent rules in [AGENTS.md](AGENTS.md).

Simulated results are not evidence of real profitability.
