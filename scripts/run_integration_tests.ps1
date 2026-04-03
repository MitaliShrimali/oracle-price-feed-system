param(
  [string]$ApiBase = "http://127.0.0.1:8080"
)

$env:ORACLE_API_BASE = $ApiBase

Write-Host "Running aggregator tests..."
cargo test --manifest-path "backend/aggregator/Cargo.toml"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Running anchor program tests..."
cargo test --manifest-path "oracle_program/oracle_integration/programs/oracle_integration/Cargo.toml"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Running oracle_service tests (incl ignored integration with --ignored)..."
cargo test --manifest-path "backend/oracle_service/Cargo.toml" -- --ignored
exit $LASTEXITCODE
