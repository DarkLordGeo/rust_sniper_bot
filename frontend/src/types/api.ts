// Mirrors backend/src/domain. Optional (`| null`) values are UNKNOWN, never zero.

export type Verdict = "reject" | "insufficient_data" | "eligible";
export type CheckStatus = "pass" | "warn" | "fail" | "unknown";
export type Severity = "info" | "low" | "medium" | "high" | "critical";
export type ConnectionState = "disabled" | "connecting" | "connected" | "disconnected";
export type Source = "demo" | "live" | "replay";

export interface Token {
  mint: string;
  name: string;
  symbol: string;
  uri: string;
  creator: string;
  deployer: string;
  bonding_curve: string;
  token_program: string | null;
  quote_mint: string | null;
  create_signature: string;
  create_slot: number;
  created_at: string;
  detected_at: string;
  initial_real_token_reserves: number;
  token_total_supply: number;
  virtual_token_reserves: number;
  virtual_sol_reserves: number;
  real_token_reserves: number;
  real_sol_reserves: number;
  curve_complete: boolean;
  is_mayhem_mode: boolean | null;
  is_holder_reward: boolean | null;
  mint_authority: string | null;
  freeze_authority: string | null;
  authorities_checked_at: string | null;
  source: Source;
  risk_score: number | null;
  risk_verdict: Verdict | null;
  risk_confidence: number | null;
  price_sol: number | null;
  market_cap_sol: number | null;
  progress_pct: number | null;
  liquidity_sol: number | null;
  sol_quoted: boolean;
}

export interface RiskFinding {
  check: string;
  title: string;
  status: CheckStatus;
  severity: Severity;
  detail: string;
  points: number;
}

export interface RiskAssessment {
  mint: string;
  score: number;
  verdict: Verdict;
  confidence: number;
  findings: RiskFinding[];
  missing_information: string[];
  rejection_reasons: string[];
  engine_version: string;
  assessed_at: string;
}

export interface TokenEvent {
  id: number;
  mint: string;
  event_type: string;
  signature: string;
  slot: number;
  payload: Record<string, unknown>;
  source: Source;
  received_at: string;
}

export interface TokenDetail {
  token: Token;
  risk: RiskAssessment | null;
  events: TokenEvent[];
}

export interface EngineCounters {
  notifications: number;
  tokens_detected: number;
  duplicates: number;
  decode_errors: number;
  failed_tx_skipped: number;
  truncated_logs: number;
  reconnects: number;
  storage_errors: number;
}

export interface EngineStatus {
  mode: "demo" | "live" | "off";
  provider: string;
  connection: ConnectionState;
  started_at: string;
  uptime_secs: number;
  last_event_at: string | null;
  last_slot: number | null;
  counters: EngineCounters;
  paper_trading_only: boolean;
  live_trading_enabled: boolean;
}

export interface EngineEvent {
  id: number;
  level: "debug" | "info" | "warn" | "error";
  kind: string;
  message: string;
  details: Record<string, unknown>;
  created_at: string;
}

export interface Statistics {
  simulated: true;
  tokens: { detected: number; last_hour: number; rejected: number; insufficient_data: number; eligible: number; unassessed: number };
  paper: {
    starting_balance_sol: number;
    balance_sol: number;
    active_positions: number;
    closed_positions: number;
    realized_pnl_sol: number;
    unrealized_pnl_sol: number | null;
    trades_total: number;
    trades_failed: number;
    fees_paid_sol: number;
  };
}

export interface PaperPosition {
  id: string;
  mint: string;
  symbol: string | null;
  status: string;
  size_lamports: number;
  token_amount: number;
  entry_price_sol: number | null;
  current_price_sol: number | null;
  exit_price_sol: number | null;
  take_profit_pct: number | null;
  stop_loss_pct: number | null;
  realized_pnl_lamports: number | null;
  exit_reason: string | null;
  opened_at: string;
  closed_at: string | null;
}

export interface PaperTrade {
  id: string;
  position_id: string;
  mint: string;
  side: "buy" | "sell";
  status: "filled" | "partial" | "failed";
  requested_lamports: number;
  filled_lamports: number | null;
  token_amount: number | null;
  quoted_price_sol: number | null;
  fill_price_sol: number | null;
  slippage_bps: number | null;
  trade_fee_lamports: number | null;
  network_fee_lamports: number | null;
  execution_delay_ms: number | null;
  failure_reason: string | null;
  exit_reason: string | null;
  realized_pnl_lamports: number | null;
  simulated: true;
  executed_at: string;
}

export type WsMessage =
  | { type: "engine_status"; data: EngineStatus }
  | { type: "token_detected"; data: Token }
  | { type: "risk_updated"; data: RiskAssessment }
  | { type: "engine_log"; data: EngineEvent }
  | { type: "position_updated"; data: PaperPosition }
  | { type: "trade_executed"; data: PaperTrade }
  | { type: "resync"; data: { missed: number } };
