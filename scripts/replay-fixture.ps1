#Requires -Version 5.1
param([string]$Scenario = "kogmaw_prismatic_open")
$ErrorActionPreference = "Stop"

Write-Host "==> Launching offline desktop overlay sandbox: [$Scenario]" -ForegroundColor Cyan
$env:HEXTACTICS_SENSOR_MODE = "fixture_replay"
$env:HEXTACTICS_FIXTURE_SCENARIO = $Scenario

Push-Location (Join-Path $PSScriptRoot "..")
try {
    npm run tauri dev
} finally {
    Remove-Item Env:\HEXTACTICS_SENSOR_MODE -ErrorAction SilentlyContinue
    Remove-Item Env:\HEXTACTICS_FIXTURE_SCENARIO -ErrorAction SilentlyContinue
    Pop-Location
}
