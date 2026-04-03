-- Canonical schema (mirrors migrations 001 + 002)
CREATE TABLE IF NOT EXISTS prices (
    id BIGSERIAL PRIMARY KEY,
    symbol TEXT NOT NULL,
    price NUMERIC NOT NULL,
    confidence NUMERIC,
    source TEXT DEFAULT 'consensus',
    timestamp TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_prices_symbol_ts ON prices(symbol, timestamp DESC);

CREATE TABLE IF NOT EXISTS oracle_health_metrics (
    id BIGSERIAL PRIMARY KEY,
    symbol TEXT NOT NULL,
    source TEXT NOT NULL,
    is_healthy BOOLEAN NOT NULL,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    update_latency_ms INTEGER,
    confidence_bps BIGINT,
    checked_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_oracle_health_symbol_checked_at
    ON oracle_health_metrics(symbol, checked_at DESC);

CREATE TABLE IF NOT EXISTS deviation_alerts (
    id BIGSERIAL PRIMARY KEY,
    symbol TEXT NOT NULL,
    alert_type TEXT NOT NULL,
    message TEXT NOT NULL,
    observed_price NUMERIC,
    reference_price NUMERIC,
    deviation_bps BIGINT,
    source TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_deviation_alerts_symbol_created_at
    ON deviation_alerts(symbol, created_at DESC);

CREATE TABLE IF NOT EXISTS source_reliability_stats (
    id BIGSERIAL PRIMARY KEY,
    symbol TEXT NOT NULL,
    source TEXT NOT NULL,
    total_updates BIGINT NOT NULL DEFAULT 0,
    stale_updates BIGINT NOT NULL DEFAULT 0,
    rejected_updates BIGINT NOT NULL DEFAULT 0,
    avg_latency_ms NUMERIC,
    uptime_ratio NUMERIC,
    window_start TIMESTAMPTZ NOT NULL,
    window_end TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_source_reliability_symbol_source_window
    ON source_reliability_stats(symbol, source, window_end DESC);

-- Backward-compatible projections.
CREATE OR REPLACE VIEW health_logs AS
SELECT
    id,
    source AS service,
    CASE WHEN is_healthy THEN 'healthy' ELSE 'degraded' END AS status,
    checked_at
FROM oracle_health_metrics;

CREATE OR REPLACE VIEW alerts AS
SELECT
    id,
    symbol,
    alert_type,
    message,
    created_at
FROM deviation_alerts;
