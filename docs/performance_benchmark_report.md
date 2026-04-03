# Performance Benchmark Report

## Run Context

- Date: 2026-03-23
- Environment: local Windows machine, Docker Redis/Postgres, `mode=mock`
- Service: `backend/oracle_service`
- Endpoint benchmarked: `GET /oracle/prices`
- Tool: `scripts/benchmark_oracle_api.ps1`

## Command

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\benchmark_oracle_api.ps1 -BaseUrl "http://127.0.0.1:8080" -Requests 400
```

## Results

- requests: `400/400`
- avg_ms: `11.96`
- p50_ms: `10.35`
- p95_ms: `14.61`
- p99_ms: `19.46`

## Interpretation

- API latency for cached current-price reads is low in local setup.
- This validates Redis-backed read path responsiveness.
- External network/testnet latency and production load testing are still required to claim target SLOs in real deployment.
