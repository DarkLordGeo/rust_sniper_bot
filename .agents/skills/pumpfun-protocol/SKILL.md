---
name: pumpfun-protocol
description: Pump.fun bonding-curve program facts and decoding rules. Use before changing backend/src/protocol or relying on any Pump.fun layout, fee or PDA.
---
Source of truth: https://github.com/pump-fun/pump-public-docs (`idl/pump.json`, `docs/`). Re-check its README changelog before protocol work: layouts change often (2026: create_v2, Token-2022, pump-coin quote mints, block-0 tax, 206-byte BondingCurve).
- Program `6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P`; Global PDA `["global"]` = `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf`; curve PDA `["bonding-curve", mint]`.
- Events are Anchor `emit!` → `Program data: <base64>`; discriminator = sha256("event:<Name>")[..8]. Only accept data emitted while the Pump program is top of the invoke stack (`events::parse_logs`), else any Anchor program could spoof a `CreateEvent`.
- Appended fields are `Option` (older payloads are shorter). Never default them.
- Quote may be SOL (default pubkey) or another pump coin. Only compute SOL price/market cap for SOL pairs.
- Market cap = vSOL * supply / vTOKEN (official fee docs). Fees are market-cap tiered via the pump_fees `FeeConfig` account; any flat fee is an approximation and must be labelled as one.
- Do not use `pump-rust-client` (proprietary licence). Write small decoders and test them against the IDL plus real fixtures.
