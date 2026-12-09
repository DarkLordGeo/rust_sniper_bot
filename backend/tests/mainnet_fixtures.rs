//! Decoding verified against real mainnet transactions (no DB, no network).
mod common;

use sniper::protocol::bonding_curve::bonding_curve_pda;
use sniper::protocol::events::parse_logs;
use sniper::risk::check_pda_consistency;
use sniper::domain::CheckStatus;

#[test]
fn real_create_transactions_decode_exactly_once() {
    for fx in common::mainnet_fixtures() {
        assert!(!fx.failed);
        let parsed = parse_logs(&fx.logs);
        assert!(parsed.decode_errors.is_empty(), "{}: {:?}", fx.signature, parsed.decode_errors);
        assert!(!parsed.truncated);
        assert_eq!(parsed.creates.len(), 1, "{}", fx.signature);
        let ev = &parsed.creates[0];
        assert_eq!(ev.mint.to_string(), fx.expected_mint);
        // Independent on-chain truth: the event's bonding curve is the PDA of its mint.
        assert_eq!(ev.bonding_curve, bonding_curve_pda(&ev.mint));
        assert_eq!(check_pda_consistency(ev).status, CheckStatus::Pass);
        assert_eq!(ev.quote_mint.map(|q| q.to_string()), fx.expected_quote_mint);
        // Current layout: every appended field is present.
        assert!(ev.token_program.is_some() && ev.depth.is_some() && ev.is_holder_reward.is_some());
        assert!(!ev.name.is_empty() && !ev.symbol.is_empty());
    }
}
