# Oracle Integration & Price Feed System

## Architecture

- **Ingestion layer** (`backend/oracle_service`):
  - Polls per-symbol oracle sources in a fixed interval loop.
  - Produces consensus price via median/outlier rejection.
  - Stores latest consensus in Redis and history in Postgres.
- **Consensus layer** (`backend/aggregator`):
  - Confidence-aware candidate selection.
  - Deviation-based outlier filtering.
  - Final median and confidence output.
- **On-chain layer** (`oracle_program/oracle_integration`):
  - Oracle config account management.
  - Pyth/Switchboard read + validation entrypoints.

## Data Flow

1. Pull source prices (mock or Pyth mode today).
2. Normalize exponents and compute consensus.
3. Write latest value to Redis key `{symbol}`.
4. Write source breakdown to Redis key `sources:{symbol}`.
5. Insert historical row into Postgres `prices`.
6. Broadcast over WebSocket (`/oracle/ws`) for real-time consumers.

## API Surface

- `GET /oracle/price/:symbol`: latest symbol price.
- `GET /oracle/prices`: latest prices for configured symbols.
- `GET /oracle/history/:symbol?limit=200`: historical points from Postgres.
- `GET /oracle/sources/:symbol`: latest per-source values.
- `GET /oracle/health`: service uptime and symbol health.
- `GET /oracle/ws`: streaming JSON events.

## WebSocket Protocol

Two event types are emitted:

- `price_update`
```json
{
  "type": "price_update",
  "symbol": "BTCUSD",
  "price": "65321.42",
  "confidence": "312.45",
  "timestamp": 1710000000
}
```

- `health_alert`
```json
{
  "type": "health_alert",
  "symbol": "BTCUSD",
  "failures": 11,
  "max_failures": 10
}
```

## Database Objects

- `prices`: historical normalized price points.
- `oracle_health_metrics`: periodic source/symbol health snapshots.
- `deviation_alerts`: large deviation or manipulation flags.
- `source_reliability_stats`: rolling reliability aggregates.

Compatibility views:
- `health_logs` -> over `oracle_health_metrics`
- `alerts` -> over `deviation_alerts`

## Operational Runbook

### Add a new symbol
1. Add `[[symbols]]` entry in `backend/oracle_service/oracle_service.toml`.
2. Provide `pyth_feed` and risk limits (`max_staleness_sec`, `max_confidence_bps`, `max_deviation_bps`).
3. Restart `oracle_service`.

### Detect oracle degradation
1. Check `GET /oracle/health`.
2. Subscribe to `/oracle/ws` and monitor `health_alert` events.
3. Query `source_reliability_stats` and `deviation_alerts`.

### Apply database migrations
1. Run `database/001_init_oracle_tables.sql`.
2. Run `database/002_backfill_compat_views.sql`.

### Local start
1. Start Redis + Postgres via `docker-compose.yml`.
2. Run `cargo run` in `backend/oracle_service`.
3. Verify:
   - `GET /oracle/prices`
   - `GET /oracle/health`
   - connect websocket to `/oracle/ws`
