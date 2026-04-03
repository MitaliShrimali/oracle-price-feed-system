# Failover Behavior Report

## Run Context

- Date: 2026-03-23
- Service running: `backend/oracle_service` in `mode=mock`
- Infrastructure: Docker Redis and PostgreSQL containers 
  (e.g., `goquant-redis-1`, `goquant-postgres-1` in local setup)

## Test 1: Redis Outage

### Command

```powershell
docker stop goquant-redis-1; Start-Sleep -Seconds 5; curl "http://127.0.0.1:8080/oracle/prices"; docker start goquant-redis-1
```

### Observed Result

- API returned:
  - `{"error":"redis unavailable: ... actively refused it ..."}`
- Service process remained running and resumed normal behavior after Redis restart.

## Test 2: Postgres Outage

### Command

```powershell
docker stop goquant-postgres-1; Start-Sleep -Seconds 5; curl "http://127.0.0.1:8080/oracle/price/BTCUSD"; docker start goquant-postgres-1
```

### Observed Result

- API returned:
  - `{"error":"db unavailable: Error occurred while creating a new object: error connecting to server"}`
- Service process remained running and resumed DB usage after Postgres restart.

## Source-Level Failover/Circuit Breaker

- Implemented in `OracleManager`:
  - per-symbol per-source consecutive failure counters
  - source circuit open on threshold breach
  - automatic cooldown-based recovery
- Config knobs:
  - `source_circuit_breaker_threshold`
  - `source_circuit_breaker_cooldown_sec`
