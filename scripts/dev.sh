#!/usr/bin/env bash
# Start Postgres, the backend and the dashboard for local development.
# Ctrl-C stops the backend and the dashboard; Postgres keeps running
# (stop it with `docker compose down`).
set -euo pipefail
cd "$(dirname "$0")/.."
if [ ! -f .env ]; then
  cp .env.example .env
  echo "Created .env from .env.example: set your own POSTGRES_PASSWORD (both lines), then re-run." >&2
  exit 1
fi
docker compose up -d --wait
cargo run --manifest-path backend/Cargo.toml &
# Kill everything this script started (its whole process group) on exit.
trap 'trap - EXIT INT TERM; kill 0 2>/dev/null' EXIT INT TERM
cd frontend
[ -d node_modules ] || npm ci
npm run dev
