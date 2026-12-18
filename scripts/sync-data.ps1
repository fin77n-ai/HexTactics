#Requires -Version 5.1
param(
    [switch]$Force,
    [string]$CustomBaseUrl = ""
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$CandidateBases = @()
if ($CustomBaseUrl -ne "") {
    $CandidateBases += $CustomBaseUrl.TrimEnd("/")
}
$CandidateBases += @(
    "https://fastly.jsdelivr.net/gh/czgreat/aramhex-data@main",
    "https://cdn.jsdelivr.net/gh/czgreat/aramhex-data@main",
    "https://raw.githubusercontent.com/czgreat/aramhex-data/main",
    "https://ghfast.top/https://raw.githubusercontent.com/czgreat/aramhex-data/main"
)

$OutDir = Join-Path $PSScriptRoot "..\data\aramhex"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "[1/2] Fetching latest.json manifest ..." -ForegroundColor Cyan
$LatestJson = $null
$ActiveBase = $null

foreach ($Base in $CandidateBases) {
    try {
        Write-Host "      Trying endpoint: $Base" -ForegroundColor DarkGray
        $LatestJson = Invoke-RestMethod -Uri "$Base/latest.json" -UseBasicParsing -TimeoutSec 15
        if ($LatestJson -and $LatestJson.path -and $LatestJson.files) {
            $ActiveBase = $Base
            break
        }
    } catch {
        Write-Host "      [WARN] Endpoint unreachable: $Base ($($_.Exception.Message))" -ForegroundColor Yellow
    }
}

$LatestOut = Join-Path $OutDir "latest.json"
if (-not $ActiveBase) {
    if ((-not $Force) -and (Test-Path $LatestOut)) {
        Write-Host "      [WARN] Remote GitHub unreachable; falling back to pre-bundled local manifest: $LatestOut" -ForegroundColor Yellow
        $LatestJson = [System.IO.File]::ReadAllText($LatestOut, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    } else {
        throw "[FAIL] Could not reach GitHub Raw or mirrors. Pass -CustomBaseUrl <mirror_url> or check network."
    }
} else {
    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($LatestOut, ($LatestJson | ConvertTo-Json -Depth 10), $Utf8NoBom)
}

$PatchPath = $LatestJson.path
Write-Host "      Source   : $(if ($ActiveBase) { $ActiveBase } else { 'Local Pre-Bundled Cache' })" -ForegroundColor Green
Write-Host "      Patch    : $($LatestJson.patch) | Valid Matches: $($LatestJson.matches) | Path: $PatchPath" -ForegroundColor Green

$RequiredFiles = @(
    "meta.json",
    "augments.json",
    "heroes.json",
    "item_metadata.json",
    "core_builds.json",
    "hero_augment_items.json",
    "hero_augments.json",
    "hero_item_recommendations.json",
    "hero_spells.json",
    "bands/top/hero_augments.json",
    "bands/top/heroes.json",
    "bands/top/hero_spells.json"
)

Write-Host "[2/2] Downloading & verifying SHA256 checksums ..." -ForegroundColor Cyan
foreach ($RelPath in $RequiredFiles) {
    $TargetFile = Join-Path $OutDir ($RelPath -replace '/', '\')
    New-Item -ItemType Directory -Force -Path (Split-Path $TargetFile -Parent) | Out-Null

    $Prop = $LatestJson.files.PSObject.Properties[$RelPath]
    $ExpectedSha = if ($Prop -and $Prop.Value.sha256) { $Prop.Value.sha256.ToLower() } else { $null }
    if (-not $ExpectedSha) {
        throw "[FAIL] Missing SHA256 metadata in latest.json for: $RelPath"
    }

    if ((-not $Force) -and (Test-Path $TargetFile)) {
        $LocalSha = (Get-FileHash -Path $TargetFile -Algorithm SHA256).Hash.ToLower()
        if ($LocalSha -eq $ExpectedSha) {
            Write-Host "  [SKIP] $RelPath (SHA256 verified)" -ForegroundColor DarkGray
            continue
        }
    }

    if (-not $ActiveBase) {
        throw "[FAIL] Offline mode active, but cached file missing or corrupted: $RelPath"
    }
    Write-Host "  [DOWN] $RelPath ..." -ForegroundColor Yellow
    Invoke-WebRequest -Uri "$ActiveBase/$PatchPath/$RelPath" -OutFile $TargetFile -UseBasicParsing -TimeoutSec 90

    $ActualSha = (Get-FileHash -Path $TargetFile -Algorithm SHA256).Hash.ToLower()
    if ($ActualSha -ne $ExpectedSha) {
        Remove-Item $TargetFile -Force -ErrorAction SilentlyContinue
        throw "[FAIL] SHA256 mismatch on $RelPath (expected $ExpectedSha, got $ActualSha)"
    }
}

Write-Host "[PASS] All $($RequiredFiles.Count) ARAM Mayhem datasets synced and SHA256-verified at: $OutDir" -ForegroundColor Green
exit 0
