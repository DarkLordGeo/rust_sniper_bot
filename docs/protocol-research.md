# Protocol & dependency research (2026-12-10)

## Pump.fun (source of truth: pump-fun/pump-public-docs, last push 2026-11-27)
| Fact | Value | Verified by |
|---|---|---|
| Program | `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P` | IDL `address`, 59 refs across reference repos |
| Global account | PDA `["global"]` = `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | test `global_pda_matches_documented_address` |
| Bonding curve | PDA `["bonding-curve", mint]`, 206 bytes (2026-11-27) | real mainnet fixtures + layout test |
| Events | Anchor `emit!` → `Program data:` base64, disc = sha256("event:Name")[..8] | `discriminators_match_anchor_rule` |
| Create | `create` (legacy, Metaplex) and `create_v2` (Token-2022, mayhem/holder-reward/quote options) both emit `CreateEvent` | both real fixtures are `CreateV2` |
| Default curve | 30 SOL / 1.073e15 virtual, 7.931e14 real, 1e15 supply, 6 decimals | Global account doc |
| Market cap | vSOL × supply / vTOKEN (lamports) | `FEE_PROGRAM_README.md` |
| Fees | Market-cap tiered via `pump_fees` FeeConfig (since 2025-09-01); fees may stay on the curve (v3 trades) | docs; **not modelled yet** |

Recent changes that matter: pump-coin quote mints up to depth 2 (non-SOL pricing!), holder-reward coins,
cashback deprecated, block-0 tax field (0 today), v3 trade instructions, synthetic migration,
negative virtual quote reserves on PumpSwap. Live run: ~330 notifications/s on public RPC, ~40% failed txs.
Transaction version 1 is live on mainnet, so `getTransaction` needs `maxSupportedTransactionVersion: 1`.

## Repositories
| Repo | Licence | Activity | Decision |
|---|---|---|---|
| pump-fun/pump-public-docs | none stated (docs/IDL) | 2026-11-27 | Reference for layouts; we encode facts + tests, do not vendor files |
| nirholas/pumpfun-rust-client (`pump-rust-client`) | **Proprietary, "All rights reserved"** | 2026-12-06, 11★ | **Rejected**: licence forbids use; also needs rustc ≥ 1.97 (we have 1.93.1) |
| chainstacklabs/pumpfun-bonkfun-bot | Apache-2.0, Python | 2026-12-09, 1.1k★ | Architecture reference only (logsSubscribe + `Program data` parsing). We added an invoke-stack check it lacks |
| rpcpool/yellowstone-grpc | AGPL-3.0 | active | Future low-latency source, via the client protocol only |
| jito-labs/searcher-examples | — | — | Not needed: no transaction submission in this project |
| anza-xyz/solana-sdk | Apache-2.0 | active | Only `solana-pubkey` 4.4 (PDA, base58); no full SDK needed |

## Dependency pins (resolved in Cargo.lock / package-lock.json)
Rust 1.93.1: tokio 1.54, axum 0.8.9, sqlx **0.8.6** (0.9 requires 1.94), tokio-tungstenite 0.27 (rustls),
solana-pubkey 4.4, serde 1, tracing 0.1, rand 0.9.
Node 22: react 19.3, vite 8.4, tailwindcss 4.3, @tanstack/react-query 5.108, typescript 5.9, vitest 5.1.
