#Requires -Version 5.1
$ErrorActionPreference = "Stop"

Write-Host "============================================================================" -ForegroundColor Cyan
Write-Host " HexTactics Pre-Code Windows Smoke Test (Data + OCR + 21:9 ROI + Mock 2999)" -ForegroundColor Cyan
Write-Host "============================================================================" -ForegroundColor Cyan

$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")

Write-Host "`n[Step 1/4] Environment Check, 15.66M Data Sync & ID Validation ..." -ForegroundColor Yellow
& (Join-Path $PSScriptRoot "setup-windows.ps1") -NonInteractive
if ($LASTEXITCODE -ne 0) { throw "[FAIL] Step 1 (setup-windows.ps1) failed." }

Write-Host "`n[Step 2/4] Rendering 1080p & 21:9 Ultrawide Pixel Fixtures ..." -ForegroundColor Yellow
& (Join-Path $PSScriptRoot "open-card-testbench.ps1") -DumpPresetsAndExit
if ($LASTEXITCODE -ne 0) { throw "[FAIL] Step 2 (open-card-testbench.ps1 -DumpPresetsAndExit) failed." }

Write-Host "`n[Step 3/4] Running Native Windows.Media.Ocr (zh-CN) & ROI Calibration ..." -ForegroundColor Yellow
$FixDir = Join-Path $RootDir "tests\fixtures"
$TestCases = @(
    "fixture_1080p_3card_pivot.png",
    "fixture_1080p_twins_punct.png",
    "fixture_21x9_4card_ultrawide.png",
    "fixture_1080p_idle_battle.png"
)
foreach ($Tc in $TestCases) {
    $Img = Join-Path $FixDir $Tc
    & (Join-Path $PSScriptRoot "test-vision-roi.ps1") -ImagePath $Img
    if ($LASTEXITCODE -ne 0) { throw "[FAIL] Step 3 failed on fixture: $Tc" }
}

Write-Host "`n[Step 4/4] Verifying Zero-Admin Loopback Mock LiveClient Server ..." -ForegroundColor Yellow
& (Join-Path $PSScriptRoot "mock-liveclient.ps1") -SelfTest
if ($LASTEXITCODE -ne 0) { throw "[FAIL] Step 4 (mock-liveclient.ps1 -SelfTest) failed." }

Write-Host "`n============================================================================" -ForegroundColor Green
Write-Host " [ALL PASS] Windows OCR, 16:9/21:9 ROI Math, Dataset & Mock 2999 Verified!" -ForegroundColor Green
Write-Host " Check annotated ROI debug images inside: $(Join-Path $RootDir 'artifacts')" -ForegroundColor Green
Write-Host "============================================================================" -ForegroundColor Green
exit 0
