//! Offline demo source. Generates SYNTHETIC Pump.fun create transactions,
//! encodes them exactly like the program does and feeds them through the same
//! log parser as live data. Every row it produces is tagged `source = demo`.
//!
//! The mix deliberately includes bad launches (spoofed bonding curve, empty
//! metadata, non-standard curves, non-SOL quote), duplicate deliveries and a
//! corrupt payload, so every pipeline path is exercised without a network.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use rand::{Rng, SeedableRng, rngs::StdRng};
use solana_pubkey::Pubkey;
use tokio::sync::mpsc;

use super::{IngestMsg, LogNotification};
use crate::domain::{ConnectionState, EventSource};
use crate::protocol::bonding_curve::bonding_curve_pda;
use crate::protocol::constants::*;
use crate::protocol::events::{CreateEvent, synthesize_create_logs};

const ADJECTIVES: &[&str] = &["Turbo", "Sleepy", "Cosmic", "Tiny", "Based", "Rapid", "Golden", "Frosty", "Neon", "Lucky"];
const NOUNS: &[&str] = &["Otter", "Falcon", "Noodle", "Badger", "Comet", "Pickle", "Walrus", "Lynx", "Mango", "Kraken"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoKind {
    Standard,
    SpoofedCurve,
    EmptyMetadata,
    NonStandardCurve,
    NonSolQuote,
    Duplicate,
    CorruptPayload,
}

pub struct DemoGenerator {
    rng: StdRng,
    slot: u64,
    recent: Vec<LogNotification>,
}

impl DemoGenerator {
    pub fn new(seed: u64) -> Self {
        Self { rng: StdRng::seed_from_u64(seed), slot: 380_000_000, recent: Vec::new() }
    }

    fn pubkey(&mut self) -> Pubkey {
        Pubkey::new_from_array(self.rng.random())
    }

    fn signature(&mut self) -> String {
        let bytes: [u8; 64] = std::array::from_fn(|_| self.rng.random());
        bs58::encode(bytes).into_string()
    }

    fn pick_kind(&mut self) -> DemoKind {
        match self.rng.random_range(0..100) {
            0..70 => DemoKind::Standard,
            70..76 => DemoKind::SpoofedCurve,
            76..82 => DemoKind::EmptyMetadata,
            82..88 => DemoKind::NonStandardCurve,
            88..92 => DemoKind::NonSolQuote,
            92..98 if !self.recent.is_empty() => DemoKind::Duplicate,
            98..100 => DemoKind::CorruptPayload,
            _ => DemoKind::Standard,
        }
    }

    /// Next synthetic notification; `now_unix` is injected for determinism.
    pub fn next(&mut self, now_unix: i64) -> (DemoKind, LogNotification) {
        let kind = self.pick_kind();
        self.slot += self.rng.random_range(1..12);
        if kind == DemoKind::Duplicate {
            let i = self.rng.random_range(0..self.recent.len());
            return (kind, self.recent[i].clone());
        }

        let adj = ADJECTIVES[self.rng.random_range(0..ADJECTIVES.len())];
        let noun = NOUNS[self.rng.random_range(0..NOUNS.len())];
        let mint = self.pubkey();
        let creator = self.pubkey();
        let mut ev = CreateEvent {
            name: format!("{adj} {noun}"),
            symbol: format!("{}{}", &adj[..2], &noun[..2]).to_uppercase(),
            uri: format!("https://ipfs.io/ipfs/demo{}", self.rng.random::<u32>()),
            mint,
            bonding_curve: bonding_curve_pda(&mint),
            user: creator,
            creator,
            timestamp: now_unix,
            virtual_token_reserves: DOC_INITIAL_VIRTUAL_TOKEN_RESERVES,
            virtual_sol_reserves: DOC_INITIAL_VIRTUAL_SOL_RESERVES,
            real_token_reserves: DOC_INITIAL_REAL_TOKEN_RESERVES,
            token_total_supply: DOC_TOKEN_TOTAL_SUPPLY,
            token_program: Some(TOKEN_2022_PROGRAM_ID),
            is_mayhem_mode: Some(self.rng.random_bool(0.05)),
            is_cashback_enabled: Some(false),
            quote_mint: Some(Pubkey::default()),
            virtual_quote_reserves: Some(DOC_INITIAL_VIRTUAL_SOL_RESERVES),
            creator_fee_bps: Some(0),
            is_holder_reward: Some(self.rng.random_bool(0.2)),
            depth: Some(0),
        };
        match kind {
            DemoKind::SpoofedCurve => ev.bonding_curve = self.pubkey(),
            DemoKind::EmptyMetadata => ev.uri.clear(),
            DemoKind::NonStandardCurve => ev.virtual_sol_reserves = 42 * LAMPORTS_PER_SOL,
            DemoKind::NonSolQuote => ev.quote_mint = Some(self.pubkey()),
            _ => {}
        }

        let mut logs = synthesize_create_logs(&ev);
        if kind == DemoKind::CorruptPayload {
            let mut bytes = ev.encode();
            bytes.truncate(50);
            logs[2] = format!("Program data: {}", B64.encode(bytes));
        }
        let n = LogNotification { signature: self.signature(), slot: self.slot, logs, failed: false, source: EventSource::Demo };
        self.recent.push(n.clone());
        if self.recent.len() > 20 {
            self.recent.remove(0);
        }
        (kind, n)
    }
}

pub async fn run(interval: Duration, seed: u64, tx: mpsc::Sender<IngestMsg>) {
    tracing::info!(seed, ?interval, "demo source started (synthetic events)");
    let mut generator = DemoGenerator::new(seed);
    if tx
        .send(IngestMsg::Connection { state: ConnectionState::Connected, detail: format!("demo generator, seed {seed}") })
        .await
        .is_err()
    {
        return;
    }
    let mut ticker = tokio::time::interval(interval);
    loop {
        ticker.tick().await;
        let (kind, n) = generator.next(chrono::Utc::now().timestamp());
        tracing::debug!(?kind, sig = %n.signature, "demo event");
        if tx.send(IngestMsg::Notification(n)).await.is_err() {
            return; // pipeline shut down
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::events::parse_logs;

    #[test]
    fn same_seed_same_events() {
        let (mut a, mut b) = (DemoGenerator::new(7), DemoGenerator::new(7));
        for _ in 0..50 {
            let (ka, na) = a.next(1_765_000_000);
            let (kb, nb) = b.next(1_765_000_000);
            assert_eq!(ka, kb);
            assert_eq!(na.signature, nb.signature);
            assert_eq!(na.logs, nb.logs);
        }
    }

    #[test]
    fn demo_events_decode_through_real_parser() {
        let mut g = DemoGenerator::new(1);
        let (mut ok, mut corrupt) = (0, 0);
        for _ in 0..300 {
            let (kind, n) = g.next(1_765_000_000);
            let parsed = parse_logs(&n.logs);
            match kind {
                DemoKind::CorruptPayload => {
                    assert!(parsed.creates.is_empty());
                    assert_eq!(parsed.decode_errors.len(), 1);
                    corrupt += 1;
                }
                _ => {
                    assert_eq!(parsed.creates.len(), 1, "{kind:?}");
                    ok += 1;
                }
            }
        }
        assert!(ok > 200 && corrupt > 0, "ok={ok} corrupt={corrupt}");
    }
}
