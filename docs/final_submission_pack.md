# Project Summary

## Project Title
Oracle Integration & Price Feed System for Perpetual Futures DEX

## Overview
This project implements a robust oracle aggregation system designed for a perpetual futures DEX. It combines on-chain validation (Anchor program) with an off-chain aggregation and API layer to provide reliable, manipulation-resistant price feeds.

---

## Included Deliverables

### Source Code
- Anchor program (on-chain oracle validation)
- Rust backend oracle service
- Aggregator (consensus and outlier filtering)
- PostgreSQL schema and migration SQL
- Integration and unit test suites

### Documentation
- README.md
- docs/system_architecture_and_ops.md
- docs/anchor_program_security_and_tests.md
- docs/performance_benchmark_report.md
- docs/failover_report.md
- docs/testnet_integration_report.md

### Scripts
- scripts/run_integration_tests.ps1
- scripts/benchmark_oracle_api.ps1
- scripts/start_local_stack.ps1

---

## Run Instructions

```powershell
docker compose up -d
cd backend/oracle_service
$env:ORACLE_CONFIG_PATH="$PWD\oracle_service.toml"
cargo run

## API Endpoints

### REST APIs
- GET `/oracle/price/:symbol`
- GET `/oracle/prices`
- GET `/oracle/history/:symbol`
- GET `/oracle/sources/:symbol`
- GET `/oracle/health`

### WebSocket
- `/oracle/ws` — streams real-time `price_update` and `health_alert` events

---

## Testing & Benchmarking

### Run Tests
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_integration_tests.ps1
```

Benchmark template:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\benchmark_oracle_api.ps1 -BaseUrl "http://127.0.0.1:8080" -Requests 500
```

