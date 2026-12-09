//! Pump.fun bonding-curve program constants.
//!
//! Source of truth: `idl/pump.json` in https://github.com/pump-fun/pump-public-docs
//! (checked 2026-12-10, README "Block 0 Tax (November 27)"). Discriminators are
//! verified in tests against Anchor's `sha256("<namespace>:<Name>")[..8]` rule,
//! so a silent IDL rename would fail CI rather than mis-decode in production.

use solana_pubkey::{Pubkey, pubkey};

/// Pump.fun bonding curve program (IDL `address`).
pub const PUMP_PROGRAM_ID: Pubkey = pubkey!("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");

/// `Global` config account, PDA of `["global"]` (documented in PUMP_PROGRAM_README.md).
pub const PUMP_GLOBAL_ACCOUNT: Pubkey = pubkey!("4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf");

/// SPL Token and Token-2022 program ids. `CreateEvent::token_program` tells us which one.
pub const SPL_TOKEN_PROGRAM_ID: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022_PROGRAM_ID: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

pub const EVENT_CREATE_DISCRIMINATOR: [u8; 8] = [27, 114, 169, 77, 222, 235, 99, 118];
pub const EVENT_TRADE_DISCRIMINATOR: [u8; 8] = [189, 219, 127, 211, 78, 230, 97, 238];
pub const EVENT_COMPLETE_DISCRIMINATOR: [u8; 8] = [95, 114, 97, 156, 212, 46, 152, 8];
pub const ACCOUNT_BONDING_CURVE_DISCRIMINATOR: [u8; 8] = [23, 183, 248, 55, 96, 216, 172, 96];
pub const ACCOUNT_GLOBAL_DISCRIMINATOR: [u8; 8] = [167, 232, 232, 177, 200, 108, 114, 127];

/// PDA seeds.
pub const SEED_BONDING_CURVE: &[u8] = b"bonding-curve";
pub const SEED_GLOBAL: &[u8] = b"global";

/// Pump.fun mints use 6 decimals; SOL uses 9.
pub const TOKEN_DECIMALS: u32 = 6;
pub const LAMPORTS_PER_SOL: u64 = 1_000_000_000;

/// Default curve parameters as published for the mainnet `Global` account.
/// These are *documentation values* used only to flag curves that differ from
/// the standard launch; live code should read `Global` from chain.
pub const DOC_INITIAL_VIRTUAL_TOKEN_RESERVES: u64 = 1_073_000_000_000_000;
pub const DOC_INITIAL_VIRTUAL_SOL_RESERVES: u64 = 30_000_000_000;
pub const DOC_INITIAL_REAL_TOKEN_RESERVES: u64 = 793_100_000_000_000;
pub const DOC_TOKEN_TOTAL_SUPPLY: u64 = 1_000_000_000_000_000;

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn anchor_disc(namespace: &str, name: &str) -> [u8; 8] {
        let h = Sha256::digest(format!("{namespace}:{name}").as_bytes());
        h[..8].try_into().unwrap()
    }

    #[test]
    fn discriminators_match_anchor_rule() {
        assert_eq!(anchor_disc("event", "CreateEvent"), EVENT_CREATE_DISCRIMINATOR);
        assert_eq!(anchor_disc("event", "TradeEvent"), EVENT_TRADE_DISCRIMINATOR);
        assert_eq!(anchor_disc("event", "CompleteEvent"), EVENT_COMPLETE_DISCRIMINATOR);
        assert_eq!(anchor_disc("account", "BondingCurve"), ACCOUNT_BONDING_CURVE_DISCRIMINATOR);
        assert_eq!(anchor_disc("account", "Global"), ACCOUNT_GLOBAL_DISCRIMINATOR);
    }
}
