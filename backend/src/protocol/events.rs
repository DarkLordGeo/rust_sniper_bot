//! Pump.fun Anchor events (`emit!`), carried in transaction logs as
//! `Program data: <base64>` lines.
//!
//! Layouts follow `idl/pump.json` `types.CreateEvent`. Fields appended by later
//! protocol upgrades are decoded as `Option` so that older payloads (e.g. in
//! historical replays) still decode instead of being dropped.

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use solana_pubkey::Pubkey;

use super::borsh::{DecodeError, Reader, Writer};
use super::constants::{EVENT_CREATE_DISCRIMINATOR, PUMP_PROGRAM_ID};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateEvent {
    pub name: String,
    pub symbol: String,
    pub uri: String,
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    /// Fee payer / deployer that signed `create`.
    pub user: Pubkey,
    pub creator: Pubkey,
    pub timestamp: i64,
    pub virtual_token_reserves: u64,
    pub virtual_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub token_total_supply: u64,
    // ---- appended by later upgrades; absent on older payloads ----
    pub token_program: Option<Pubkey>,
    pub is_mayhem_mode: Option<bool>,
    pub is_cashback_enabled: Option<bool>,
    pub quote_mint: Option<Pubkey>,
    pub virtual_quote_reserves: Option<u64>,
    pub creator_fee_bps: Option<u64>,
    pub is_holder_reward: Option<bool>,
    pub depth: Option<u8>,
}

impl CreateEvent {
    /// Decode an event payload (discriminator included).
    pub fn decode(data: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(data);
        r.expect_discriminator(&EVENT_CREATE_DISCRIMINATOR)?;
        Ok(Self {
            name: r.string()?,
            symbol: r.string()?,
            uri: r.string()?,
            mint: r.pubkey()?,
            bonding_curve: r.pubkey()?,
            user: r.pubkey()?,
            creator: r.pubkey()?,
            timestamp: r.i64()?,
            virtual_token_reserves: r.u64()?,
            virtual_sol_reserves: r.u64()?,
            real_token_reserves: r.u64()?,
            token_total_supply: r.u64()?,
            token_program: r.optional(Reader::pubkey)?,
            is_mayhem_mode: r.optional(Reader::bool)?,
            is_cashback_enabled: r.optional(Reader::bool)?,
            quote_mint: r.optional(Reader::pubkey)?,
            virtual_quote_reserves: r.optional(Reader::u64)?,
            creator_fee_bps: r.optional(Reader::u64)?,
            is_holder_reward: r.optional(Reader::bool)?,
            depth: r.optional(Reader::u8)?,
        })
    }

    /// Encode in the current IDL layout. Used for fixtures and demo mode only;
    /// a field set to `None` truncates the payload at that point (mimicking an
    /// older layout), so all later fields must also be `None`.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.bytes(&EVENT_CREATE_DISCRIMINATOR)
            .string(&self.name)
            .string(&self.symbol)
            .string(&self.uri)
            .pubkey(&self.mint)
            .pubkey(&self.bonding_curve)
            .pubkey(&self.user)
            .pubkey(&self.creator)
            .i64(self.timestamp)
            .u64(self.virtual_token_reserves)
            .u64(self.virtual_sol_reserves)
            .u64(self.real_token_reserves)
            .u64(self.token_total_supply);
        macro_rules! tail {
            ($($field:expr => $m:ident),*) => {$(
                match $field { Some(v) => { w.$m(v); } None => return w.buf }
            )*};
        }
        tail!(
            &self.token_program => pubkey,
            self.is_mayhem_mode => bool,
            self.is_cashback_enabled => bool,
            &self.quote_mint => pubkey,
            self.virtual_quote_reserves => u64,
            self.creator_fee_bps => u64,
            self.is_holder_reward => bool,
            self.depth => u8
        );
        w.buf
    }

    /// JSON payload for `token_events` / API (pubkeys as base58 strings,
    /// u64 amounts as strings to survive JavaScript number precision).
    pub fn to_json(&self) -> serde_json::Value {
        let s = |k: &Pubkey| k.to_string();
        serde_json::json!({
            "name": self.name, "symbol": self.symbol, "uri": self.uri,
            "mint": s(&self.mint), "bonding_curve": s(&self.bonding_curve),
            "user": s(&self.user), "creator": s(&self.creator), "timestamp": self.timestamp,
            "virtual_token_reserves": self.virtual_token_reserves.to_string(),
            "virtual_sol_reserves": self.virtual_sol_reserves.to_string(),
            "real_token_reserves": self.real_token_reserves.to_string(),
            "token_total_supply": self.token_total_supply.to_string(),
            "token_program": self.token_program.as_ref().map(s),
            "is_mayhem_mode": self.is_mayhem_mode,
            "is_cashback_enabled": self.is_cashback_enabled,
            "quote_mint": self.quote_mint.as_ref().map(s),
            "virtual_quote_reserves": self.virtual_quote_reserves.map(|v| v.to_string()),
            "creator_fee_bps": self.creator_fee_bps.map(|v| v.to_string()),
            "is_holder_reward": self.is_holder_reward,
            "depth": self.depth,
        })
    }

    /// `true` if quote is SOL (`quote_mint` absent or the default pubkey).
    pub fn is_sol_quoted(&self) -> bool {
        self.quote_mint.is_none_or(|q| q == Pubkey::default())
    }
}

/// Result of scanning one transaction's logs.
#[derive(Debug, Default)]
pub struct ParsedLogs {
    pub creates: Vec<CreateEvent>,
    /// Pump-program `Program data` lines that looked like a CreateEvent but
    /// failed to decode. Never dropped silently: the pipeline records them.
    pub decode_errors: Vec<String>,
    /// The RPC node truncated the logs; events after the cut are missing.
    pub truncated: bool,
}

/// Extract Pump.fun `CreateEvent`s from a transaction's log messages.
///
/// Tracks the program invocation stack so that only `Program data` emitted by
/// the Pump program itself is considered: any Anchor program with an event
/// named `CreateEvent` shares the same discriminator, so matching on the
/// discriminator alone would accept spoofed events.
pub fn parse_logs(logs: &[String]) -> ParsedLogs {
    let pump = PUMP_PROGRAM_ID.to_string();
    let mut stack: Vec<&str> = Vec::new();
    let mut out = ParsedLogs::default();

    for line in logs {
        if let Some(rest) = line.strip_prefix("Program ") {
            if let Some(data) = rest.strip_prefix("data: ") {
                if stack.last() != Some(&pump.as_str()) {
                    continue;
                }
                let Ok(bytes) = B64.decode(data.trim()) else {
                    out.decode_errors.push("invalid base64 in Program data".into());
                    continue;
                };
                if bytes.len() < 8 || bytes[..8] != EVENT_CREATE_DISCRIMINATOR {
                    continue; // another Pump event (Trade, Complete, ...)
                }
                match CreateEvent::decode(&bytes) {
                    Ok(ev) => out.creates.push(ev),
                    Err(e) => out.decode_errors.push(format!("CreateEvent: {e}")),
                }
                continue;
            }
            let mut parts = rest.split_whitespace();
            let (Some(program), Some(action)) = (parts.next(), parts.next()) else {
                continue;
            };
            match action {
                "invoke" => stack.push(program),
                "success" | "failed" | "failed:" => {
                    stack.pop();
                }
                _ => {}
            }
        } else if line.starts_with("Log truncated") {
            out.truncated = true;
        }
    }
    out
}

/// Render a create event as the log lines a real `create` would produce.
/// Demo mode and tests feed these through `parse_logs`.
pub fn synthesize_create_logs(ev: &CreateEvent) -> Vec<String> {
    let p = PUMP_PROGRAM_ID.to_string();
    vec![
        format!("Program {p} invoke [1]"),
        "Program log: Instruction: CreateV2".to_string(),
        format!("Program data: {}", B64.encode(ev.encode())),
        format!("Program {p} consumed 120000 of 200000 compute units"),
        format!("Program {p} success"),
    ]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::protocol::constants::*;

    pub fn sample_event() -> CreateEvent {
        CreateEvent {
            name: "Test Coin".into(),
            symbol: "TEST".into(),
            uri: "https://ipfs.io/ipfs/QmTest".into(),
            mint: Pubkey::new_from_array([1; 32]),
            bonding_curve: Pubkey::new_from_array([2; 32]),
            user: Pubkey::new_from_array([3; 32]),
            creator: Pubkey::new_from_array([3; 32]),
            timestamp: 1_765_000_000,
            virtual_token_reserves: DOC_INITIAL_VIRTUAL_TOKEN_RESERVES,
            virtual_sol_reserves: DOC_INITIAL_VIRTUAL_SOL_RESERVES,
            real_token_reserves: DOC_INITIAL_REAL_TOKEN_RESERVES,
            token_total_supply: DOC_TOKEN_TOTAL_SUPPLY,
            token_program: Some(TOKEN_2022_PROGRAM_ID),
            is_mayhem_mode: Some(false),
            is_cashback_enabled: Some(false),
            quote_mint: Some(Pubkey::default()),
            virtual_quote_reserves: Some(DOC_INITIAL_VIRTUAL_SOL_RESERVES),
            creator_fee_bps: Some(0),
            is_holder_reward: Some(false),
            depth: Some(0),
        }
    }

    #[test]
    fn create_event_roundtrip_current_layout() {
        let ev = sample_event();
        let bytes = ev.encode();
        assert_eq!(CreateEvent::decode(&bytes).unwrap(), ev);
    }

    #[test]
    fn create_event_decodes_older_truncated_layout() {
        let mut ev = sample_event();
        ev.token_program = None;
        ev.is_mayhem_mode = None;
        ev.is_cashback_enabled = None;
        ev.quote_mint = None;
        ev.virtual_quote_reserves = None;
        ev.creator_fee_bps = None;
        ev.is_holder_reward = None;
        ev.depth = None;
        let decoded = CreateEvent::decode(&ev.encode()).unwrap();
        assert_eq!(decoded, ev);
        assert!(decoded.is_sol_quoted());
    }

    #[test]
    fn create_event_rejects_wrong_discriminator_and_truncation() {
        let mut bytes = sample_event().encode();
        assert!(CreateEvent::decode(&bytes[..40]).is_err());
        bytes[0] ^= 0xff;
        assert_eq!(CreateEvent::decode(&bytes), Err(DecodeError::Discriminator));
    }

    #[test]
    fn create_event_rejects_huge_string_length() {
        let mut w = Writer::default();
        w.bytes(&EVENT_CREATE_DISCRIMINATOR).bytes(&u32::MAX.to_le_bytes());
        assert!(matches!(CreateEvent::decode(&w.buf), Err(DecodeError::StringTooLong(_))));
    }

    #[test]
    fn parse_logs_finds_create_event() {
        let ev = sample_event();
        let parsed = parse_logs(&synthesize_create_logs(&ev));
        assert_eq!(parsed.creates, vec![ev]);
        assert!(parsed.decode_errors.is_empty());
    }

    #[test]
    fn parse_logs_ignores_spoofed_event_from_other_program() {
        let ev = sample_event();
        let logs: Vec<String> = synthesize_create_logs(&ev)
            .into_iter()
            .map(|l| l.replace(&PUMP_PROGRAM_ID.to_string(), "Spoof1111111111111111111111111111111111111"))
            .collect();
        assert!(parse_logs(&logs).creates.is_empty());
    }

    #[test]
    fn parse_logs_ignores_data_from_inner_cpi_of_other_program() {
        let ev = sample_event();
        let p = PUMP_PROGRAM_ID.to_string();
        let data = format!("Program data: {}", B64.encode(ev.encode()));
        let logs = vec![
            format!("Program {p} invoke [1]"),
            "Program Other11111111111111111111111111111111111 invoke [2]".to_string(),
            data.clone(),
            "Program Other11111111111111111111111111111111111 success".to_string(),
            data,
            format!("Program {p} success"),
        ];
        assert_eq!(parse_logs(&logs).creates.len(), 1);
    }

    #[test]
    fn parse_logs_reports_corrupt_payload_and_truncation() {
        let mut bytes = sample_event().encode();
        bytes.truncate(30);
        let p = PUMP_PROGRAM_ID.to_string();
        let logs = vec![
            format!("Program {p} invoke [1]"),
            format!("Program data: {}", B64.encode(bytes)),
            "Program data: !!!notbase64".to_string(),
            "Log truncated".to_string(),
        ];
        let parsed = parse_logs(&logs);
        assert!(parsed.creates.is_empty());
        assert_eq!(parsed.decode_errors.len(), 2);
        assert!(parsed.truncated);
    }
}
