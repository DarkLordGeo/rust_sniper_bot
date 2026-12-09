//! `BondingCurve` account decoding and constant-product curve math.
//!
//! Layout: `idl/pump.json` `types.BondingCurve` (206 bytes incl. discriminator
//! as of 2026-11-27). Accounts written before a field was appended are shorter;
//! per PUMP_PROGRAM_README.md the missing trailing fields read as 0/false/default,
//! which we represent as `None` so callers can tell "absent" from "zero".

use solana_pubkey::Pubkey;

use super::borsh::{DecodeError, Reader};
use super::constants::{
    ACCOUNT_BONDING_CURVE_DISCRIMINATOR, LAMPORTS_PER_SOL, PUMP_PROGRAM_ID, SEED_BONDING_CURVE,
    TOKEN_DECIMALS,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BondingCurve {
    pub virtual_token_reserves: u64,
    /// Named `virtual_quote_reserves` in the current IDL; lamports for SOL pairs.
    pub virtual_quote_reserves: u64,
    pub real_token_reserves: u64,
    pub real_quote_reserves: u64,
    pub token_total_supply: u64,
    pub complete: bool,
    pub creator: Option<Pubkey>,
    pub is_mayhem_mode: Option<bool>,
    pub is_cashback_coin: Option<bool>,
    pub quote_mint: Option<Pubkey>,
    pub creator_fee_bps: Option<u64>,
    pub can_edit_creator_fee: Option<bool>,
    pub is_holder_reward: Option<bool>,
    pub creator_fee: Option<u64>,
    pub protocol_fees: Option<u64>,
    pub depth: Option<u8>,
    pub initial_virtual_quote_reserves: Option<u64>,
    pub post_complete_base_out: Option<u64>,
    pub post_complete_quote_in: Option<u64>,
    pub created_at_slot: Option<u64>,
    pub tax_exempt_creator: Option<Pubkey>,
}

impl BondingCurve {
    pub fn decode(data: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(data);
        r.expect_discriminator(&ACCOUNT_BONDING_CURVE_DISCRIMINATOR)?;
        Ok(Self {
            virtual_token_reserves: r.u64()?,
            virtual_quote_reserves: r.u64()?,
            real_token_reserves: r.u64()?,
            real_quote_reserves: r.u64()?,
            token_total_supply: r.u64()?,
            complete: r.bool()?,
            creator: r.optional(Reader::pubkey)?,
            is_mayhem_mode: r.optional(Reader::bool)?,
            is_cashback_coin: r.optional(Reader::bool)?,
            quote_mint: r.optional(Reader::pubkey)?,
            creator_fee_bps: r.optional(Reader::u64)?,
            can_edit_creator_fee: r.optional(Reader::bool)?,
            is_holder_reward: r.optional(Reader::bool)?,
            creator_fee: r.optional(Reader::u64)?,
            protocol_fees: r.optional(Reader::u64)?,
            depth: r.optional(Reader::u8)?,
            initial_virtual_quote_reserves: r.optional(Reader::u64)?,
            post_complete_base_out: r.optional(Reader::u64)?,
            post_complete_quote_in: r.optional(Reader::u64)?,
            created_at_slot: r.optional(Reader::u64)?,
            tax_exempt_creator: r.optional(Reader::pubkey)?,
        })
    }
}

/// Derive the bonding curve PDA: seeds `["bonding-curve", mint]`.
pub fn bonding_curve_pda(mint: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[SEED_BONDING_CURVE, mint.as_ref()], &PUMP_PROGRAM_ID).0
}

/// Spot price in SOL per whole token, from virtual reserves. `None` if the
/// curve has no virtual token reserves (undefined price).
pub fn spot_price_sol(virtual_sol_lamports: u64, virtual_token_raw: u64) -> Option<f64> {
    if virtual_token_raw == 0 {
        return None;
    }
    let sol = virtual_sol_lamports as f64 / LAMPORTS_PER_SOL as f64;
    let tokens = virtual_token_raw as f64 / 10f64.powi(TOKEN_DECIMALS as i32);
    Some(sol / tokens)
}

/// Market cap in lamports, exactly as `bondingCurveMarketCap` in the official
/// fee docs: `virtual_sol * supply / virtual_token`.
pub fn market_cap_lamports(virtual_sol: u64, virtual_token: u64, supply: u64) -> Option<u64> {
    if virtual_token == 0 {
        return None;
    }
    let mc = (virtual_sol as u128) * (supply as u128) / (virtual_token as u128);
    u64::try_from(mc).ok()
}

/// Bonding curve progress in percent: share of the initially sellable real
/// token reserves already bought. Derived metric (not an on-chain field).
pub fn progress_pct(initial_real_token: u64, real_token: u64) -> Option<f64> {
    if initial_real_token == 0 || real_token > initial_real_token {
        return None;
    }
    Some((initial_real_token - real_token) as f64 * 100.0 / initial_real_token as f64)
}

/// Tokens received for `sol_in_net` lamports (after fees) on the constant
/// product curve, capped by real reserves. Ignores the synthetic-migration
/// edge case on the final buy (see SYNTHETIC_MIGRATION.md).
pub fn tokens_out_for_sol(virtual_sol: u64, virtual_token: u64, real_token: u64, sol_in_net: u64) -> u64 {
    if sol_in_net == 0 || virtual_token == 0 {
        return 0;
    }
    let k = virtual_sol as u128 * virtual_token as u128;
    let new_sol = virtual_sol as u128 + sol_in_net as u128;
    // Round the new token reserve up so we never over-credit the buyer.
    let new_token = k.div_ceil(new_sol);
    let out = (virtual_token as u128).saturating_sub(new_token);
    out.min(real_token as u128) as u64
}

/// Lamports received (before fees) for selling `tokens_in` raw tokens.
pub fn sol_out_for_tokens(virtual_sol: u64, virtual_token: u64, tokens_in: u64) -> u64 {
    if tokens_in == 0 || virtual_sol == 0 {
        return 0;
    }
    let k = virtual_sol as u128 * virtual_token as u128;
    let new_token = virtual_token as u128 + tokens_in as u128;
    let new_sol = k.div_ceil(new_token);
    (virtual_sol as u128).saturating_sub(new_sol) as u64
}

/// Fee in lamports at `bps` basis points, rounded up (conservative for us).
pub fn fee_lamports(amount: u64, bps: u64) -> u64 {
    ((amount as u128 * bps as u128).div_ceil(10_000)) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::borsh::Writer;
    use crate::protocol::constants::*;
    use solana_pubkey::pubkey;

    fn encode_core(complete: bool) -> Writer {
        let mut w = Writer::default();
        w.bytes(&ACCOUNT_BONDING_CURVE_DISCRIMINATOR)
            .u64(1_072_999_999_992_855)
            .u64(30_000_000_013)
            .u64(793_099_999_992_855)
            .u64(13)
            .u64(DOC_TOKEN_TOTAL_SUPPLY)
            .bool(complete);
        w
    }

    /// Values from the documented mainnet example account
    /// EsmVk4MTsoT71JFaRM5DWFZboKpMQjfY6EYzAgUuksXw (PUMP_PROGRAM_README.md).
    #[test]
    fn decodes_legacy_documented_example() {
        let w = encode_core(false);
        let bc = BondingCurve::decode(&w.buf).unwrap();
        assert_eq!(bc.real_quote_reserves, 13);
        assert!(!bc.complete);
        assert_eq!(bc.creator, None);
        assert_eq!(bc.tax_exempt_creator, None);
    }

    #[test]
    fn decodes_full_current_layout_206_bytes() {
        let mut w = encode_core(true);
        let creator = Pubkey::new_from_array([9; 32]);
        w.pubkey(&creator).bool(false).bool(false).pubkey(&Pubkey::default())
            .u64(0).bool(false).bool(true).u64(5).u64(6).u8(0).u64(30_000_000_000)
            .u64(0).u64(0).u64(123_456).pubkey(&creator);
        assert_eq!(w.buf.len(), 206, "IDL says BondingCurve is 206 bytes");
        let bc = BondingCurve::decode(&w.buf).unwrap();
        assert!(bc.complete);
        assert_eq!(bc.creator, Some(creator));
        assert_eq!(bc.is_holder_reward, Some(true));
        assert_eq!(bc.created_at_slot, Some(123_456));
        assert_eq!(bc.tax_exempt_creator, Some(creator));
    }

    #[test]
    fn global_pda_matches_documented_address() {
        let (pda, _) = Pubkey::find_program_address(&[SEED_GLOBAL], &PUMP_PROGRAM_ID);
        assert_eq!(pda, PUMP_GLOBAL_ACCOUNT);
    }

    #[test]
    fn bonding_curve_pda_is_deterministic_and_off_curve() {
        let mint = pubkey!("So11111111111111111111111111111111111111112");
        let a = bonding_curve_pda(&mint);
        assert_eq!(a, bonding_curve_pda(&mint));
        assert!(!a.is_on_curve());
    }

    #[test]
    fn initial_curve_math() {
        let p = spot_price_sol(DOC_INITIAL_VIRTUAL_SOL_RESERVES, DOC_INITIAL_VIRTUAL_TOKEN_RESERVES).unwrap();
        // 30 SOL / 1.073e9 tokens ≈ 2.796e-8 SOL per token
        assert!((p - 2.795899e-8).abs() < 1e-13, "{p}");
        let mc = market_cap_lamports(DOC_INITIAL_VIRTUAL_SOL_RESERVES, DOC_INITIAL_VIRTUAL_TOKEN_RESERVES, DOC_TOKEN_TOTAL_SUPPLY).unwrap();
        assert_eq!(mc, 27_958_993_476); // ≈ 27.96 SOL
        assert_eq!(progress_pct(DOC_INITIAL_REAL_TOKEN_RESERVES, DOC_INITIAL_REAL_TOKEN_RESERVES), Some(0.0));
        assert_eq!(progress_pct(DOC_INITIAL_REAL_TOKEN_RESERVES, 0), Some(100.0));
        assert_eq!(progress_pct(0, 0), None);
        assert_eq!(spot_price_sol(1, 0), None);
    }

    #[test]
    fn buy_then_sell_never_profits_on_curve() {
        let (vs, vt, rt) = (DOC_INITIAL_VIRTUAL_SOL_RESERVES, DOC_INITIAL_VIRTUAL_TOKEN_RESERVES, DOC_INITIAL_REAL_TOKEN_RESERVES);
        let sol_in = LAMPORTS_PER_SOL;
        let out = tokens_out_for_sol(vs, vt, rt, sol_in);
        assert!(out > 0);
        let back = sol_out_for_tokens(vs + sol_in, vt - out, out);
        assert!(back <= sol_in, "round trip must not create SOL: {back} > {sol_in}");
    }

    #[test]
    fn buy_capped_by_real_reserves() {
        assert_eq!(tokens_out_for_sol(30_000_000_000, 1_073_000_000_000_000, 1_000, u64::MAX / 2), 1_000);
    }

    #[test]
    fn fee_rounds_up() {
        assert_eq!(fee_lamports(10_000, 100), 100);
        assert_eq!(fee_lamports(1, 100), 1);
        assert_eq!(fee_lamports(0, 100), 0);
    }
}
