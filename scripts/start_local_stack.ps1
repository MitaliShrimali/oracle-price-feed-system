param(
    [switch]$NoFrontend
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Write-Host "Starting Docker services (Postgres + Redis)..."
Push-Location $root
docker compose up -d | Out-Host

Write-Host "Applying database migrations..."
Get-Content -Raw "database/001_init_oracle_tables.sql" | docker exec -i goquant-postgres-1 psql -U postgres -d goquant | Out-Host
docker exec goquant-postgres-1 psql -U postgres -d goquant -c "ALTER TABLE prices ADD COLUMN IF NOT EXISTS source TEXT DEFAULT 'consensus';" | Out-Host
docker exec goquant-postgres-1 psql -U postgres -d goquant -c "DROP TABLE IF EXISTS health_logs; DROP TABLE IF EXISTS alerts;" | Out-Host
Get-Content -Raw "database/002_backfill_compat_views.sql" | docker exec -i goquant-postgres-1 psql -U postgres -d goquant | Out-Host
Pop-Location

Write-Host "Starting backend oracle service..."
Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd `"$root\backend\oracle_service`"; `$env:ORACLE_CONFIG_PATH=`"`$PWD\oracle_service.toml`"; cargo run"

if (-not $NoFrontend) {
    Write-Host "Starting frontend dashboard..."
    Start-Process powershell -ArgumentList "-NoExit", "-Command", "cd `"$root\frontend`"; npm start"
}

Write-Host ""
Write-Host "Done."
Write-Host "Backend API: http://127.0.0.1:8080/oracle/health"
if (-not $NoFrontend) {
    Write-Host "Dashboard UI: http://127.0.0.1:3000"
}
