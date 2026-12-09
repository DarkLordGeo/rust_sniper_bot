---
name: security-testing
description: Security and test checklist for any change. Use before finishing a change or reviewing one.
---
- Secrets: nothing from `.env` in logs, errors, API responses or the UI (`tests/pipeline_db.rs::rest_endpoints` asserts settings do not leak).
- Untrusted input: every on-chain byte is attacker-controlled. Bounds-checked reads, string length caps (`borsh::MAX_STRING_LEN`), no panics on bad data, invoke-stack check for events.
- API is read-only and binds to 127.0.0.1 by default. If it is ever exposed, add auth first.
- Tests to keep green: protocol decoding (IDL + mainnet fixtures), risk paths, dedup (memory + DB), reconnect (mock WS server), migrations (`CHECK (simulated)`), API status codes, WS push.
- Fixtures must be real (captured) or produced by the same encoder that tests the decoder; label synthetic data as such.
