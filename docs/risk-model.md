# Risk model (risk-v0.1)

Every check returns **pass / warn / fail / unknown**. Unknown is never a pass: it adds 0 points but
lowers **confidence** (weighted share of checks with data).

| Check | Data source | Fail/Warn rule | Weight |
|---|---|---|---|
| Bonding curve address | event vs PDA(mint) | mismatch ⇒ critical fail (spoof/inconsistent) | 2 |
| Metadata | event | empty name/symbol/URI ⇒ fail 25; non https/ipfs/ar URI ⇒ warn 10 | 1 |
| Curve parameters | event vs documented Global | inconsistent ⇒ fail 50; non-standard ⇒ warn 15 | 1 |
| Quote asset | event | non-SOL ⇒ warn 20 (SOL pricing unsupported) | 1 |
| Mint / freeze authority | mint account (Phase 3) | active ⇒ critical fail | 2 + 2 |
| Token-2022 extensions | mint account (Phase 3) | unknown until inspected | 1 |
| Holder / creator concentration | largest accounts (Phase 3) | top10 >50% fail 40, >30% warn 15; creator >20% fail 40, >5% warn 15 | 1.5 + 1.5 |
| Creator activity | our DB (24h) | ≥5 launches fail 35, ≥2 warn 10; fewer = unknown (we only see launches since start) | 1 |
| Mayhem mode | event | warn 5 | 0.5 |

**Verdict**: critical fail ⇒ `reject`; score > 40 ⇒ `reject`; confidence < 0.7 ⇒
`insufficient_data`; else `eligible` ("passed the checks we could run", **not** "safe").
With create-event data only, confidence is ~0.38, so every live token is `insufficient_data`
until Phase 3 enrichment lands. That is intended.
