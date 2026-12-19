#Requires -Version 5.1
param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

try {
    Write-Host "============================================================" -ForegroundColor Cyan
    Write-Host "  HexTactics v3.0 - Windows Pre-Flight & Portable Packager" -ForegroundColor Cyan
    Write-Host "============================================================" -ForegroundColor Cyan

    # 1. Pre-Flight Checks
    Write-Host "`n[1/5] Running Windows pre-flight checks..." -ForegroundColor Yellow

    $osBuild = [Environment]::OSVersion.Version.Build
    if ($osBuild -lt 19041) {
        Write-Warning "Windows build $osBuild detected (< 19041). Windows Graphics Capture (WGC) requires Win10 2004+ (build 19041). Will fall back to BitBlt."
    } else {
        Write-Host "  [OK] Windows OS Build: $osBuild (WGC borderless capture supported)" -ForegroundColor Green
    }

    $wv2Guid = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    $wv2Paths = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$wv2Guid",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$wv2Guid"
    )
    $wv2Found = $false
    foreach ($p in $wv2Paths) {
        if (Test-Path $p) {
            $wv2Found = $true
            break
        }
    }
    if ($wv2Found) {
        Write-Host "  [OK] Microsoft Edge WebView2 Runtime detected." -ForegroundColor Green
    } else {
        Write-Warning "Microsoft Edge WebView2 Runtime not found in registry. Install from https://developer.microsoft.com/en-us/microsoft-edge/webview2/"
    }

    try {
        $null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
        $lang = New-Object Windows.Globalization.Language("zh-Hans-CN")
        if (-not [Windows.Media.Ocr.OcrEngine]::IsLanguageSupported($lang)) {
            Write-Warning "Missing zh-CN OCR pack! Run as Admin: Add-WindowsCapability -Online -Name Language.OCR~~~zh-CN~0.0.1.0"
        } else {
            Write-Host "  [OK] WinRT zh-Hans-CN OCR Language Pack available." -ForegroundColor Green
        }
    } catch {
        Write-Warning "Could not probe WinRT OCR pack ($($_.Exception.Message)). Ensure zh-CN OCR capability is installed."
    }

    foreach ($tool in @("node", "npm", "cargo")) {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "Required tool '$tool' was not found in PATH. Please install it and retry."
        }
        Write-Host "  [OK] Found tool: $tool" -ForegroundColor Green
    }

    # 2. Quality & Safety Gate
    if (-not $SkipTests) {
        Write-Host "`n[2/5] Running full verification & anti-cheat gate (scripts/verify-all.ps1)..." -ForegroundColor Yellow
        & (Join-Path $PSScriptRoot "verify-all.ps1")
        if ($LASTEXITCODE -ne 0) {
            throw "verify-all.ps1 failed with exit code $LASTEXITCODE"
        }
    } else {
        Write-Host "`n[2/5] Skipping verification gate (-SkipTests specified)." -ForegroundColor DarkYellow
    }

    # 3. Build Standalone Release Exe
    Write-Host "`n[3/5] Building frontend dist and standalone release executable..." -ForegroundColor Yellow
    npm run build
    if ($LASTEXITCODE -ne 0) {
        throw "npm run build failed with exit code $LASTEXITCODE"
    }

    cargo build --release --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }

    $exePath = Join-Path $RepoRoot "src-tauri\target\release\hextactics.exe"
    if (-not (Test-Path $exePath)) {
        throw "Expected release binary not found at $exePath"
    }

    # 4. Post-Build Binary PE Anti-Cheat Scan
    Write-Host "`n[4/5] Running post-build Layer 3 PE anti-cheat scan..." -ForegroundColor Yellow
    & (Join-Path $PSScriptRoot "check-anticheat-safety.ps1")
    if ($LASTEXITCODE -ne 0) {
        throw "check-anticheat-safety.ps1 failed with exit code $LASTEXITCODE"
    }

    # 5. Assemble Portable Folder
    Write-Host "`n[5/5] Assembling portable package at dist-windows\HexTactics-Portable..." -ForegroundColor Yellow
    $portableDir = Join-Path $RepoRoot "dist-windows\HexTactics-Portable"
    if (Test-Path $portableDir) {
        Remove-Item -Recurse -Force $portableDir
    }
    New-Item -ItemType Directory -Path $portableDir -Force | Out-Null

    Copy-Item -Path $exePath -Destination (Join-Path $portableDir "hextactics.exe") -Force
    foreach ($dir in @("data", "config")) {
        $srcDir = Join-Path $RepoRoot $dir
        if (Test-Path $srcDir) {
            Copy-Item -Path $srcDir -Destination (Join-Path $portableDir $dir) -Recurse -Force
        }
    }
    foreach ($doc in @("README.md", "CHANGELOG.md")) {
        $srcDoc = Join-Path $RepoRoot $doc
        if (Test-Path $srcDoc) {
            Copy-Item -Path $srcDoc -Destination (Join-Path $portableDir $doc) -Force
        }
    }

    $launcherPath = Join-Path $portableDir "start-hextactics.bat"
    "@echo off`r`nstart `"`" `"%~dp0hextactics.exe`"`r`n" | Set-Content -Path $launcherPath -Encoding Ascii -NoNewline

    Write-Host "`n[DONE] Portable build ready: $portableDir" -ForegroundColor Green
    Write-Host "       Double-click start-hextactics.bat or run hextactics.exe directly." -ForegroundColor Green
}
finally {
    Pop-Location
}
