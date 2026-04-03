-- Backward-compatible aliases for existing integrations.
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
