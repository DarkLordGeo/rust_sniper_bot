-- Solana Sniper initial schema. PAPER TRADING ONLY.
-- Raw on-chain amounts are stored as BIGINT in base units (lamports / raw
-- token units); all values seen on Pump.fun fit in i64 and conversions are
-- checked in Rust.

CREATE TABLE tokens (
    mint                         TEXT PRIMARY KEY,
    name                         TEXT NOT NULL,
    symbol                       TEXT NOT NULL,
    uri                          TEXT NOT NULL,
    creator                      TEXT NOT NULL,
    deployer                     TEXT NOT NULL,
    bonding_curve                TEXT NOT NULL,
    token_program                TEXT,
    quote_mint                   TEXT,
    create_signature             TEXT NOT NULL,
    create_slot                  BIGINT NOT NULL CHECK (create_slot >= 0),
    created_at                   TIMESTAMPTZ NOT NULL,          -- on-chain event timestamp
    detected_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    initial_virtual_token_reserves BIGINT NOT NULL CHECK (initial_virtual_token_reserves >= 0),
    initial_virtual_sol_reserves BIGINT NOT NULL CHECK (initial_virtual_sol_reserves >= 0),
    initial_real_token_reserves  BIGINT NOT NULL CHECK (initial_real_token_reserves >= 0),
    token_total_supply           BIGINT NOT NULL CHECK (token_total_supply >= 0),
    virtual_token_reserves       BIGINT NOT NULL CHECK (virtual_token_reserves >= 0),
    virtual_sol_reserves         BIGINT NOT NULL CHECK (virtual_sol_reserves >= 0),
    real_token_reserves          BIGINT NOT NULL CHECK (real_token_reserves >= 0),
    real_sol_reserves            BIGINT NOT NULL DEFAULT 0 CHECK (real_sol_reserves >= 0),
    curve_complete               BOOLEAN NOT NULL DEFAULT false,
    curve_updated_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    is_mayhem_mode               BOOLEAN,
    is_cashback_enabled          BOOLEAN,
    is_holder_reward             BOOLEAN,
    -- NULL + authorities_checked_at NULL  => not fetched (unknown)
    -- NULL + authorities_checked_at set   => verified revoked
    mint_authority               TEXT,
    freeze_authority             TEXT,
    authorities_checked_at       TIMESTAMPTZ,
    source                       TEXT NOT NULL CHECK (source IN ('demo', 'live', 'replay'))
);
CREATE INDEX tokens_detected_at_idx ON tokens (detected_at DESC);
CREATE INDEX tokens_creator_idx ON tokens (creator);
CREATE INDEX tokens_create_slot_idx ON tokens (create_slot DESC);

CREATE TABLE token_events (
    id           BIGSERIAL PRIMARY KEY,
    mint         TEXT NOT NULL REFERENCES tokens (mint) ON DELETE CASCADE,
    event_type   TEXT NOT NULL,
    signature    TEXT NOT NULL,
    slot         BIGINT NOT NULL CHECK (slot >= 0),
    payload      JSONB NOT NULL,
    source       TEXT NOT NULL CHECK (source IN ('demo', 'live', 'replay')),
    received_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT token_events_dedup UNIQUE (signature, event_type, mint)
);
CREATE INDEX token_events_mint_idx ON token_events (mint, received_at DESC);

CREATE TABLE risk_assessments (
    id                   BIGSERIAL PRIMARY KEY,
    mint                 TEXT NOT NULL REFERENCES tokens (mint) ON DELETE CASCADE,
    score                SMALLINT NOT NULL CHECK (score BETWEEN 0 AND 100),
    verdict              TEXT NOT NULL CHECK (verdict IN ('reject', 'insufficient_data', 'eligible')),
    confidence           REAL NOT NULL CHECK (confidence BETWEEN 0 AND 1),
    findings             JSONB NOT NULL,
    missing_information  JSONB NOT NULL,
    rejection_reasons    JSONB NOT NULL,
    engine_version       TEXT NOT NULL,
    assessed_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX risk_assessments_mint_idx ON risk_assessments (mint, assessed_at DESC);
CREATE INDEX risk_assessments_verdict_idx ON risk_assessments (verdict);

CREATE TABLE strategies (
    id          BIGSERIAL PRIMARY KEY,
    name        TEXT NOT NULL,
    version     INTEGER NOT NULL DEFAULT 1,
    params      JSONB NOT NULL,
    enabled     BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT strategies_name_version UNIQUE (name, version)
);

CREATE TABLE paper_positions (
    id                     UUID PRIMARY KEY,
    strategy_id            BIGINT REFERENCES strategies (id),
    mint                   TEXT NOT NULL REFERENCES tokens (mint),
    status                 TEXT NOT NULL CHECK (status IN ('opening', 'open', 'closing', 'closed', 'failed')),
    size_lamports          BIGINT NOT NULL CHECK (size_lamports > 0),
    token_amount           BIGINT NOT NULL DEFAULT 0 CHECK (token_amount >= 0),
    entry_price_sol        DOUBLE PRECISION,
    current_price_sol      DOUBLE PRECISION,
    exit_price_sol         DOUBLE PRECISION,
    take_profit_pct        DOUBLE PRECISION,
    stop_loss_pct          DOUBLE PRECISION,
    realized_pnl_lamports  BIGINT,
    exit_reason            TEXT,
    opened_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at              TIMESTAMPTZ,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX paper_positions_status_idx ON paper_positions (status);
CREATE INDEX paper_positions_mint_idx ON paper_positions (mint);
-- At most one non-terminal position per token.
CREATE UNIQUE INDEX paper_positions_one_active_per_mint
    ON paper_positions (mint) WHERE status IN ('opening', 'open', 'closing');

CREATE TABLE paper_trades (
    id                     UUID PRIMARY KEY,
    position_id            UUID NOT NULL REFERENCES paper_positions (id) ON DELETE CASCADE,
    mint                   TEXT NOT NULL,
    side                   TEXT NOT NULL CHECK (side IN ('buy', 'sell')),
    status                 TEXT NOT NULL CHECK (status IN ('filled', 'partial', 'failed')),
    requested_lamports     BIGINT NOT NULL CHECK (requested_lamports >= 0),
    filled_lamports        BIGINT,
    token_amount           BIGINT,
    quoted_price_sol       DOUBLE PRECISION,
    fill_price_sol         DOUBLE PRECISION,
    slippage_bps           INTEGER,
    trade_fee_lamports     BIGINT,
    network_fee_lamports   BIGINT,
    execution_delay_ms     INTEGER,
    failure_reason         TEXT,
    exit_reason            TEXT,
    realized_pnl_lamports  BIGINT,
    -- Hard guard: this database never records a non-simulated trade.
    simulated              BOOLEAN NOT NULL DEFAULT true CHECK (simulated),
    executed_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX paper_trades_position_idx ON paper_trades (position_id);
CREATE INDEX paper_trades_executed_at_idx ON paper_trades (executed_at DESC);

CREATE TABLE engine_events (
    id          BIGSERIAL PRIMARY KEY,
    level       TEXT NOT NULL CHECK (level IN ('debug', 'info', 'warn', 'error')),
    kind        TEXT NOT NULL,
    message     TEXT NOT NULL,
    details     JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX engine_events_created_at_idx ON engine_events (created_at DESC);
CREATE INDEX engine_events_level_idx ON engine_events (level, created_at DESC);
