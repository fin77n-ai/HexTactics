#Requires -Version 5.1
param(
    [switch]$NonInteractive,
    [switch]$StrictToolchain
)
$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")

# Step 0: Remove NTFS Zone.Identifier blocks from cross-OS copied scripts
Get-ChildItem -Path $RootDir -Recurse -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue

Write-Host "==> [Stage 1/4] Checking Toolchain, WebView2 & WinRT zh-CN OCR (Zero Admin) ..." -ForegroundColor Cyan

$MissingTools = @()
foreach ($Cmd in @("rustc", "cargo", "node", "npm")) {
    $Found = Get-Command $Cmd -ErrorAction SilentlyContinue
    if (-not $Found) {
        $MissingTools += $Cmd
        Write-Host "  [WARN] Missing [$Cmd] in PATH." -ForegroundColor Yellow
    } else {
        Write-Host "  [PASS] $Cmd : $(& $Cmd --version)" -ForegroundColor Green
    }
}

if ($MissingTools.Count -gt 0) {
    Write-Host "  [HINT] Install missing build tools via winget:" -ForegroundColor Yellow
    Write-Host "         winget install Rustlang.Rustup OpenJS.NodeJS.LTS Microsoft.VisualStudio.2022.BuildTools" -ForegroundColor Yellow
    if ($StrictToolchain) {
        throw "[FAIL] Missing required build tools: $($MissingTools -join ', ')"
    }
}

# Zero-admin WebView2 Runtime detection
$Wv2RegPaths = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
)
$Wv2Version = $null
foreach ($Rp in $Wv2RegPaths) {
    if (Test-Path $Rp) {
        $Pv = (Get-ItemProperty -Path $Rp -ErrorAction SilentlyContinue).pv
        if ($Pv -and $Pv -ne "0.0.0.0") { $Wv2Version = $Pv; break }
    }
}
if ($Wv2Version) {
    Write-Host "  [PASS] Edge WebView2 Runtime : $Wv2Version" -ForegroundColor Green
} else {
    Write-Host "  [WARN] WebView2 Runtime not detected in standard registry keys (Windows 11 usually bundles it)." -ForegroundColor Yellow
}

# Zero-admin WinRT check for Windows.Media.Ocr zh-CN
$ZhOcrReady = $false
try {
    $null = [Windows.Media.Ocr.OcrEngine, Windows.Media.Ocr, ContentType = WindowsRuntime]
    $null = [Windows.Globalization.Language, Windows.Foundation, ContentType = WindowsRuntime]
    $Lang = New-Object Windows.Globalization.Language("zh-CN")
    $ZhOcrReady = [Windows.Media.Ocr.OcrEngine]::IsLanguageSupported($Lang)
} catch {
    $ZhOcrReady = $false
}

if (-not $ZhOcrReady) {
    Write-Host "  [WARN] Windows zh-CN OCR language pack missing! Run once in Admin PowerShell:" -ForegroundColor Yellow
    Write-Host '         Add-WindowsCapability -Online -Name "Language.OCR~~~zh-CN~0.0.1.0"' -ForegroundColor Yellow
} else {
    Write-Host "  [PASS] Windows.Media.Ocr (zh-CN) ready in user mode." -ForegroundColor Green
}

Write-Host "==> [Stage 2/4] Configuring .env.local (UTF-8 without BOM) ..." -ForegroundColor Cyan
$EnvFile = Join-Path $RootDir ".env.local"
if (-not (Test-Path $EnvFile)) {
    $EnvLines = @(
        "HEXTACTICS_LLM_ENABLED=false",
        "HEXTACTICS_LLM_BASE_URL=https://api.deepseek.com/v1",
        "HEXTACTICS_LLM_MODEL=deepseek-chat",
        "HEXTACTICS_LLM_API_KEY="
    )
    if (-not $NonInteractive) {
        $InputKey = Read-Host "Optional BYOK API Key for grayscreen 2-line brief (Press Enter to skip & stay 100% local)"
        if ($InputKey -and $InputKey.Trim() -ne "") {
            $EnvLines = @(
                "HEXTACTICS_LLM_ENABLED=true",
                "HEXTACTICS_LLM_BASE_URL=https://api.deepseek.com/v1",
                "HEXTACTICS_LLM_MODEL=deepseek-chat",
                "HEXTACTICS_LLM_API_KEY=$($InputKey.Trim())"
            )
        }
    }
    [System.IO.File]::WriteAllLines($EnvFile, $EnvLines, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "  [PASS] Wrote $EnvFile (no BOM)." -ForegroundColor Green
} else {
    Write-Host "  [SKIP] $EnvFile already exists." -ForegroundColor DarkGray
}

Write-Host "==> [Stage 3/4] Syncing 15.66M ARAM Mayhem dataset & building item recipes ..." -ForegroundColor Cyan
& (Join-Path $PSScriptRoot "sync-data.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& (Join-Path $PSScriptRoot "validate-data.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "==> [Stage 4/4] Running ACE / Vanguard anti-cheat safety gate ..." -ForegroundColor Cyan
& (Join-Path $PSScriptRoot "check-anticheat-safety.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[PASS] Windows workspace bootstrap complete!" -ForegroundColor Green
exit 0
