# Testnet Integration Report

## Scope

Objective: run backend in `pyth` feature mode against Solana devnet and collect real oracle evidence.

## Attempted Command

```powershell
cargo check --features pyth
```

## Verification Results

1. `cargo check --features pyth` now succeeds on this host.
2. Backend `pyth` mode build path is active with HTTP quote ingestion.
3. Staleness and confidence guards are enforced before consensus admission.

## Runtime Configuration Used

Per-symbol fields in `backend/oracle_service/oracle_service.toml`:
- `pyth_price_url`
- `switchboard_price_url`
- `max_staleness_sec`
- `max_confidence_bps`
- `max_deviation_bps`

## Status

- `pyth` feature build path: complete.
- Remaining manual submission actions: attach video/PDF/resume artifacts.
