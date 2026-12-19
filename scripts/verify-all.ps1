#Requires -Version 5.1
$ErrorActionPreference = "Stop"
$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")

& (Join-Path $PSScriptRoot "check-anticheat-safety.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& (Join-Path $PSScriptRoot "validate-data.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Push-Location $RootDir
try {
    cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] cargo clippy failed ($LASTEXITCODE)" }

    cargo test --manifest-path src-tauri/Cargo.toml
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] cargo test failed ($LASTEXITCODE)" }

    npx tsc --noEmit
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] tsc typecheck failed ($LASTEXITCODE)" }

    npm test
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] vitest frontend tests failed ($LASTEXITCODE)" }

    npm run build
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] frontend build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

Write-Host "[PASS] All HexTactics quality & anti-cheat gates passed!" -ForegroundColor Green
exit 0
