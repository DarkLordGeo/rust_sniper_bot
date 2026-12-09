//! Risk engine. Every check is a pure function over [`TokenFacts`] and returns
//! one [`RiskFinding`]. Checks whose inputs are missing return `Unknown`, which
//! lowers confidence instead of counting as a pass.

use chrono::Utc;
use solana_pubkey::Pubkey;

use crate::config::RiskConfig;
use crate::domain::{CheckStatus, RiskAssessment, RiskFinding, Severity, Verdict};
use crate::protocol::bonding_curve::bonding_curve_pda;
use crate::protocol::constants::{
    DOC_INITIAL_REAL_TOKEN_RESERVES, DOC_INITIAL_VIRTUAL_SOL_RESERVES, DOC_INITIAL_VIRTUAL_TOKEN_RESERVES,
    DOC_TOKEN_TOTAL_SUPPLY, TOKEN_2022_PROGRAM_ID,
};
use crate::protocol::events::CreateEvent;

pub const ENGINE_VERSION: &str = "risk-v0.1";

/// On-chain authority data from the mint account (fetched in Phase 3).
#[derive(Debug, Clone)]
pub struct MintAuthorities {
    pub mint_authority: Option<Pubkey>,
    pub freeze_authority: Option<Pubkey>,
}

/// Holder distribution (fetched in Phase 3). Percentages of total supply,
/// excluding the bonding curve's own token account.
#[derive(Debug, Clone)]
pub struct HolderStats {
    pub top10_pct: f64,
    pub creator_pct: f64,
}

/// Everything the risk engine may know about a token. `None` = not fetched.
#[derive(Debug, Clone)]
pub struct TokenFacts<'a> {
    pub event: &'a CreateEvent,
    pub authorities: Option<MintAuthorities>,
    pub holders: Option<HolderStats>,
    /// Number of tokens this creator launched in the recent window.
    pub creator_recent_launches: Option<u32>,
}

/// Check weights for confidence: how much each check matters if unknown.
const WEIGHTS: &[(&str, f32)] = &[
    ("pda_consistency", 2.0),
    ("metadata", 1.0),
    ("curve_parameters", 1.0),
    ("quote_mint", 1.0),
    ("mint_authority", 2.0),
    ("freeze_authority", 2.0),
    ("token_extensions", 1.0),
    ("holder_concentration", 1.5),
    ("creator_concentration", 1.5),
    ("creator_activity", 1.0),
    ("mayhem_mode", 0.5),
];

fn finding(check: &str, title: &str, status: CheckStatus, severity: Severity, points: u8, detail: impl Into<String>) -> RiskFinding {
    RiskFinding { check: check.into(), title: title.into(), status, severity, points, detail: detail.into() }
}

fn unknown(check: &str, title: &str, detail: &str) -> RiskFinding {
    finding(check, title, CheckStatus::Unknown, Severity::Info, 0, detail)
}

pub fn check_pda_consistency(ev: &CreateEvent) -> RiskFinding {
    let expected = bonding_curve_pda(&ev.mint);
    if expected == ev.bonding_curve {
        finding("pda_consistency", "Bonding curve address", CheckStatus::Pass, Severity::Info, 0,
            "bonding_curve equals PDA([\"bonding-curve\", mint])")
    } else {
        finding("pda_consistency", "Bonding curve address", CheckStatus::Fail, Severity::Critical, 100,
            format!("event bonding_curve {} != derived PDA {expected}", ev.bonding_curve))
    }
}

pub fn check_metadata(ev: &CreateEvent) -> RiskFinding {
    let (name, symbol, uri) = (ev.name.trim(), ev.symbol.trim(), ev.uri.trim());
    let mut problems = Vec::new();
    if name.is_empty() { problems.push("empty name"); }
    if symbol.is_empty() { problems.push("empty symbol"); }
    if uri.is_empty() { problems.push("empty metadata URI"); }
    if symbol.len() > 16 { problems.push("unusually long symbol"); }
    if !problems.is_empty() {
        return finding("metadata", "Token metadata", CheckStatus::Fail, Severity::Medium, 25, problems.join(", "));
    }
    if uri.starts_with("https://") || uri.starts_with("ipfs://") || uri.starts_with("ar://") {
        finding("metadata", "Token metadata", CheckStatus::Pass, Severity::Info, 0,
            "name, symbol and URI present (URI content not fetched yet)")
    } else {
        finding("metadata", "Token metadata", CheckStatus::Warn, Severity::Low, 10,
            format!("URI scheme not https/ipfs/ar: {uri:.60}"))
    }
}

pub fn check_curve_parameters(ev: &CreateEvent) -> RiskFinding {
    let standard = ev.virtual_token_reserves == DOC_INITIAL_VIRTUAL_TOKEN_RESERVES
        && ev.virtual_sol_reserves == DOC_INITIAL_VIRTUAL_SOL_RESERVES
        && ev.real_token_reserves == DOC_INITIAL_REAL_TOKEN_RESERVES
        && ev.token_total_supply == DOC_TOKEN_TOTAL_SUPPLY;
    if ev.real_token_reserves > ev.token_total_supply || ev.virtual_token_reserves < ev.real_token_reserves {
        return finding("curve_parameters", "Initial curve parameters", CheckStatus::Fail, Severity::High, 50,
            "inconsistent reserves (real > supply or virtual < real)");
    }
    if standard {
        finding("curve_parameters", "Initial curve parameters", CheckStatus::Pass, Severity::Info, 0,
            "matches documented Global defaults (30 SOL / 1.073B virtual, 1B supply)")
    } else {
        finding("curve_parameters", "Initial curve parameters", CheckStatus::Warn, Severity::Medium, 15,
            format!("non-standard launch: vSOL={} vTok={} supply={}", ev.virtual_sol_reserves, ev.virtual_token_reserves, ev.token_total_supply))
    }
}

pub fn check_quote_mint(ev: &CreateEvent) -> RiskFinding {
    match ev.quote_mint {
        None => unknown("quote_mint", "Quote asset", "older event layout without quote_mint; assumed SOL by protocol docs"),
        Some(q) if q == Pubkey::default() => finding("quote_mint", "Quote asset", CheckStatus::Pass, Severity::Info, 0, "SOL-paired"),
        Some(q) => finding("quote_mint", "Quote asset", CheckStatus::Warn, Severity::Medium, 20,
            format!("non-SOL quote mint {q}; SOL pricing not supported yet")),
    }
}

pub fn check_authorities(a: Option<&MintAuthorities>) -> [RiskFinding; 2] {
    let Some(a) = a else {
        return [
            unknown("mint_authority", "Mint authority", "mint account not fetched"),
            unknown("freeze_authority", "Freeze authority", "mint account not fetched"),
        ];
    };
    [
        match a.mint_authority {
            None => finding("mint_authority", "Mint authority", CheckStatus::Pass, Severity::Info, 0, "revoked"),
            Some(k) => finding("mint_authority", "Mint authority", CheckStatus::Fail, Severity::Critical, 100, format!("active: {k} can mint more supply")),
        },
        match a.freeze_authority {
            None => finding("freeze_authority", "Freeze authority", CheckStatus::Pass, Severity::Info, 0, "revoked"),
            Some(k) => finding("freeze_authority", "Freeze authority", CheckStatus::Fail, Severity::Critical, 100, format!("active: {k} can freeze holder accounts")),
        },
    ]
}

pub fn check_token_extensions(ev: &CreateEvent) -> RiskFinding {
    match ev.token_program {
        Some(p) if p == TOKEN_2022_PROGRAM_ID => unknown("token_extensions", "Token-2022 extensions",
            "Token-2022 mint: extensions (transfer fee/hook, permanent delegate) not inspected yet"),
        Some(_) => finding("token_extensions", "Token-2022 extensions", CheckStatus::Pass, Severity::Info, 0, "classic SPL Token mint (no extensions)"),
        None => unknown("token_extensions", "Token-2022 extensions", "token program not in event"),
    }
}

pub fn check_holders(h: Option<&HolderStats>) -> [RiskFinding; 2] {
    let Some(h) = h else {
        return [
            unknown("holder_concentration", "Holder concentration", "holder distribution not fetched"),
            unknown("creator_concentration", "Creator concentration", "creator balance not fetched"),
        ];
    };
    let top = if h.top10_pct > 50.0 {
        finding("holder_concentration", "Holder concentration", CheckStatus::Fail, Severity::High, 40, format!("top 10 hold {:.1}%", h.top10_pct))
    } else if h.top10_pct > 30.0 {
        finding("holder_concentration", "Holder concentration", CheckStatus::Warn, Severity::Medium, 15, format!("top 10 hold {:.1}%", h.top10_pct))
    } else {
        finding("holder_concentration", "Holder concentration", CheckStatus::Pass, Severity::Info, 0, format!("top 10 hold {:.1}%", h.top10_pct))
    };
    let creator = if h.creator_pct > 20.0 {
        finding("creator_concentration", "Creator concentration", CheckStatus::Fail, Severity::High, 40, format!("creator holds {:.1}%", h.creator_pct))
    } else if h.creator_pct > 5.0 {
        finding("creator_concentration", "Creator concentration", CheckStatus::Warn, Severity::Medium, 15, format!("creator holds {:.1}%", h.creator_pct))
    } else {
        finding("creator_concentration", "Creator concentration", CheckStatus::Pass, Severity::Info, 0, format!("creator holds {:.1}%", h.creator_pct))
    };
    [top, creator]
}

pub fn check_creator_activity(recent: Option<u32>) -> RiskFinding {
    match recent {
        None => unknown("creator_activity", "Creator activity", "creator history not analysed"),
        Some(n) if n >= 5 => finding("creator_activity", "Creator activity", CheckStatus::Fail, Severity::High, 35, format!("{n} launches by this creator recently (serial launcher)")),
        Some(n) if n >= 2 => finding("creator_activity", "Creator activity", CheckStatus::Warn, Severity::Medium, 10, format!("{n} launches by this creator recently")),
        Some(n) => finding("creator_activity", "Creator activity", CheckStatus::Pass, Severity::Info, 0, format!("{n} launch(es) by this creator recently")),
    }
}

pub fn check_mayhem(ev: &CreateEvent) -> RiskFinding {
    match ev.is_mayhem_mode {
        None => unknown("mayhem_mode", "Mayhem mode", "field absent in event"),
        Some(true) => finding("mayhem_mode", "Mayhem mode", CheckStatus::Warn, Severity::Low, 5, "mayhem-mode coin: different curve dynamics"),
        Some(false) => finding("mayhem_mode", "Mayhem mode", CheckStatus::Pass, Severity::Info, 0, "regular coin"),
    }
}

/// Run all checks and derive score, confidence and verdict.
pub fn assess(facts: &TokenFacts<'_>, cfg: &RiskConfig) -> RiskAssessment {
    let ev = facts.event;
    let mut findings = vec![
        check_pda_consistency(ev),
        check_metadata(ev),
        check_curve_parameters(ev),
        check_quote_mint(ev),
    ];
    findings.extend(check_authorities(facts.authorities.as_ref()));
    findings.push(check_token_extensions(ev));
    findings.extend(check_holders(facts.holders.as_ref()));
    findings.push(check_creator_activity(facts.creator_recent_launches));
    findings.push(check_mayhem(ev));

    let weight = |check: &str| WEIGHTS.iter().find(|(c, _)| *c == check).map_or(1.0, |(_, w)| *w);
    let total: f32 = findings.iter().map(|f| weight(&f.check)).sum();
    let known: f32 = findings.iter().filter(|f| f.status != CheckStatus::Unknown).map(|f| weight(&f.check)).sum();
    let confidence = if total > 0.0 { known / total } else { 0.0 };

    let score = findings.iter().map(|f| f.points as u32).sum::<u32>().min(100) as u8;
    let missing_information: Vec<String> = findings
        .iter()
        .filter(|f| f.status == CheckStatus::Unknown)
        .map(|f| format!("{}: {}", f.title, f.detail))
        .collect();
    let mut rejection_reasons: Vec<String> = findings
        .iter()
        .filter(|f| f.status == CheckStatus::Fail && f.severity == Severity::Critical)
        .map(|f| format!("{}: {}", f.title, f.detail))
        .collect();
    if rejection_reasons.is_empty() && score > cfg.max_score {
        rejection_reasons.push(format!("risk score {score} exceeds threshold {}", cfg.max_score));
    }

    let verdict = if !rejection_reasons.is_empty() {
        Verdict::Reject
    } else if confidence < cfg.min_confidence {
        Verdict::InsufficientData
    } else {
        Verdict::Eligible
    };

    RiskAssessment {
        mint: ev.mint.to_string(),
        score,
        verdict,
        confidence,
        findings,
        missing_information,
        rejection_reasons,
        engine_version: ENGINE_VERSION.into(),
        assessed_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::events::tests::sample_event;

    fn cfg() -> RiskConfig {
        RiskConfig { max_score: 40, min_confidence: 0.7 }
    }

    fn valid_event() -> CreateEvent {
        let mut ev = sample_event();
        ev.bonding_curve = bonding_curve_pda(&ev.mint);
        ev
    }

    fn full_facts(ev: &CreateEvent) -> TokenFacts<'_> {
        TokenFacts {
            event: ev,
            authorities: Some(MintAuthorities { mint_authority: None, freeze_authority: None }),
            holders: Some(HolderStats { top10_pct: 20.0, creator_pct: 1.0 }),
            creator_recent_launches: Some(1),
        }
    }

    #[test]
    fn create_event_only_is_insufficient_data_not_safe() {
        let ev = valid_event();
        let a = assess(&TokenFacts { event: &ev, authorities: None, holders: None, creator_recent_launches: None }, &cfg());
        assert_eq!(a.verdict, Verdict::InsufficientData);
        assert_eq!(a.score, 0);
        assert!(a.confidence < 0.7, "confidence {}", a.confidence);
        assert!(a.missing_information.iter().any(|m| m.starts_with("Mint authority")));
    }

    #[test]
    fn complete_clean_data_is_eligible() {
        let mut ev = valid_event();
        ev.token_program = Some(crate::protocol::constants::SPL_TOKEN_PROGRAM_ID);
        let a = assess(&full_facts(&ev), &cfg());
        assert_eq!(a.verdict, Verdict::Eligible, "{:?}", a.findings);
        assert_eq!(a.score, 0);
        assert!((a.confidence - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn spoofed_bonding_curve_is_rejected() {
        let ev = sample_event(); // bonding_curve = [2;32], not the PDA
        let a = assess(&full_facts(&ev), &cfg());
        assert_eq!(a.verdict, Verdict::Reject);
        assert!(a.rejection_reasons[0].contains("Bonding curve address"));
    }

    #[test]
    fn active_mint_authority_is_rejected() {
        let ev = valid_event();
        let mut facts = full_facts(&ev);
        facts.authorities = Some(MintAuthorities { mint_authority: Some(Pubkey::new_unique()), freeze_authority: None });
        assert_eq!(assess(&facts, &cfg()).verdict, Verdict::Reject);
    }

    #[test]
    fn active_freeze_authority_is_rejected() {
        let ev = valid_event();
        let mut facts = full_facts(&ev);
        facts.authorities = Some(MintAuthorities { mint_authority: None, freeze_authority: Some(Pubkey::new_unique()) });
        assert_eq!(assess(&facts, &cfg()).verdict, Verdict::Reject);
    }

    #[test]
    fn score_threshold_rejects_accumulated_warnings() {
        let mut ev = valid_event();
        ev.uri = String::new(); // +25
        ev.virtual_sol_reserves += 1; // +15 non-standard
        let mut facts = full_facts(&ev);
        facts.holders = Some(HolderStats { top10_pct: 35.0, creator_pct: 1.0 }); // +15
        let a = assess(&facts, &cfg());
        assert_eq!(a.score, 55);
        assert_eq!(a.verdict, Verdict::Reject);
        assert!(a.rejection_reasons[0].contains("exceeds threshold"));
    }

    #[test]
    fn metadata_checks() {
        let mut ev = valid_event();
        assert_eq!(check_metadata(&ev).status, CheckStatus::Pass);
        ev.uri = "http://insecure.example/x.json".into();
        assert_eq!(check_metadata(&ev).status, CheckStatus::Warn);
        ev.name = "  ".into();
        assert_eq!(check_metadata(&ev).status, CheckStatus::Fail);
    }

    #[test]
    fn inconsistent_reserves_fail() {
        let mut ev = valid_event();
        ev.real_token_reserves = ev.token_total_supply + 1;
        assert_eq!(check_curve_parameters(&ev).status, CheckStatus::Fail);
    }

    #[test]
    fn non_sol_quote_warns() {
        let mut ev = valid_event();
        ev.quote_mint = Some(Pubkey::new_unique());
        assert_eq!(check_quote_mint(&ev).status, CheckStatus::Warn);
    }

    #[test]
    fn creator_activity_thresholds() {
        assert_eq!(check_creator_activity(Some(7)).status, CheckStatus::Fail);
        assert_eq!(check_creator_activity(Some(3)).status, CheckStatus::Warn);
        assert_eq!(check_creator_activity(Some(1)).status, CheckStatus::Pass);
        assert_eq!(check_creator_activity(None).status, CheckStatus::Unknown);
    }
}
