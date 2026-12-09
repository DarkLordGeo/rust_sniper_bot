---
name: rust-backend
description: Conventions for the Axum/Tokio/SQLx backend in backend/. Use before adding modules, endpoints, queries or migrations.
---
- Modular monolith. Dependencies point inward: api/ingestion → pipeline → risk/protocol/storage. `protocol` and `risk` stay pure (no I/O, no async).
- SQL: runtime `sqlx::query*` with `.bind`, no string-built values. Schema changes = new file in `backend/migrations/` (never edit an applied one). Add indexes for every new list query.
- Base units in BIGINT (lamports, raw token units); convert with checked `i64::try_from` (see `storage::NewToken::from_event`).
- Errors: `thiserror` in libraries, `anyhow` only in `main`. API maps DB errors to a generic 500 and logs details (`api::ApiError`).
- Logging: `tracing` with structured fields; never log URLs or config that may hold keys.
- Tests: pure logic → unit tests next to code; DB/API/WS → `tests/*.rs` with `#[sqlx::test(migrator = "sniper::storage::MIGRATOR")]`.
- Done = `cargo clippy --all-targets -- -D warnings` and `cargo test` both clean.
