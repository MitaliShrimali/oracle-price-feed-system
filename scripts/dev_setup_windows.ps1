param(
    [switch]$RunCheck
)

$ErrorActionPreference = "Stop"

Write-Host "== Oracle Service Windows Build Preflight =="
Write-Host "Workspace: $PSScriptRoot\.."

$cargoToml = Join-Path $PSScriptRoot "..\backend\oracle_service\Cargo.toml"
if (-not (Test-Path $cargoToml)) {
    throw "Could not find backend/oracle_service/Cargo.toml"
}

Write-Host ""
Write-Host "1) Build prerequisites"
Write-Host "   - Rust toolchain (stable)"
Write-Host "   - Visual Studio C++ Build Tools"
Write-Host "   - Git"
Write-Host ""
Write-Host "2) Optional system package setup"
Write-Host "   git clone https://github.com/microsoft/vcpkg.git `"$env:USERPROFILE\vcpkg`""
Write-Host "   & `"$env:USERPROFILE\vcpkg\bootstrap-vcpkg.bat`""
Write-Host "   & `"$env:USERPROFILE\vcpkg\vcpkg.exe`" integrate install"
Write-Host "   setx VCPKG_ROOT `"$env:USERPROFILE\vcpkg`""
Write-Host ""
Write-Host "3) Build expectation"
Write-Host "   `cargo check` and `cargo check --features pyth` should both pass."
Write-Host ""

if ($RunCheck) {
    Write-Host "Running cargo check --features pyth ..."
    Push-Location (Join-Path $PSScriptRoot "..\backend\oracle_service")
    try {
        cargo check --features pyth
    }
    finally {
        Pop-Location
    }
}
else {
    Write-Host "Run with -RunCheck to execute cargo check --features pyth."
}
