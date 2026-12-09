---
name: risk-engine
description: Rules for backend/src/risk: adding checks, scoring, confidence and verdicts. Use before changing risk logic or its UI.
---
- One check = one pure fn returning a `RiskFinding` with status pass | warn | fail | unknown. Missing input ⇒ `unknown` (0 points, lowers confidence). Never `pass` by default.
- Add the check's weight to `WEIGHTS`; unit-test pass, fail and unknown paths.
- Verdict order: any critical fail ⇒ reject; score > `RISK_MAX_SCORE` ⇒ reject; confidence < `RISK_MIN_CONFIDENCE` ⇒ insufficient_data; else eligible ("passed checks", never "safe").
- Bump `ENGINE_VERSION` when scoring changes. Assessments are append-only rows.
- Phase 3 inputs to wire: mint account (authorities, Token-2022 extensions), `getTokenLargestAccounts` (exclude the bonding-curve ATA), creator history.
