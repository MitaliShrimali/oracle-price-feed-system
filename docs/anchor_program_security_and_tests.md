# Anchor Program Hardening Notes

## What was tightened

- Added strict consensus preconditions in `validate_price_consensus`:
  - Require at least 2 sources.
  - Require equal exponents for all provided prices.
  - Require all prices to be within configured staleness window.
- Added explicit error codes:
  - `InsufficientSources`
  - `StalePrice`
  - `ExponentMismatch`

## Why this matters

- Prevents single-source manipulation from being accepted as consensus.
- Prevents mixed exponent payloads from silently corrupting price scale.
- Prevents stale prices from participating in liquidation/funding decisions.

## Tests added

### On-chain helper tests (`oracle_program/.../src/lib.rs`)
- Outlier rejection case.
- Confidence-weighted source influence case.
- Chaos-style repeated rounds with injected attacker source.

### Backend consensus tests (`backend/aggregator/src/consensus.rs`)
- Flash-crash outlier filtering.
- Randomized outlier-resistance loop.

These tests target manipulation resistance and consensus stability.
