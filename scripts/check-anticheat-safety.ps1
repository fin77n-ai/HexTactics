#Requires -Version 5.1
$ErrorActionPreference = "Stop"

$RootDir = Resolve-Path (Join-Path $PSScriptRoot "..")
Write-Host "==> Running ACE / Vanguard 3-Layer Safety Gate ..." -ForegroundColor Cyan

$ForbiddenSymbols = @(
    "OpenProcess", "NtOpenProcess", "ReadProcessMemory", "WriteProcessMemory",
    "NtReadVirtualMemory", "NtWriteVirtualMemory", "VirtualAllocEx", "VirtualProtectEx",
    "CreateRemoteThread", "CreateToolhelp32Snapshot", "EnumProcesses", "EnumProcessModules",
    "K32EnumProcessModules", "SetWindowsHookEx", "GetAsyncKeyState", "SendInput",
    "mouse_event", "keybd_event", "requireAdministrator", 'uiAccess="true"'
)

$ForbiddenCrates = @(
    "sysinfo", "proc-mem", "read-process-memory", "dll-syringe",
    "hudhook", "retour", "minhook", "rdev", "device_query", "enigo"
)

$Violations = New-Object System.Collections.Generic.List[string]

# Layer 1: Source & Manifest Scan (excluding target / node_modules / dist)
foreach ($Sub in @("src-tauri", "src")) {
    $Dir = Join-Path $RootDir $Sub
    if (-not (Test-Path $Dir)) { continue }
    $Files = Get-ChildItem -Path $Dir -Recurse -File -Include *.rs,*.ts,*.tsx,*.toml,*.json,*.xml,*.manifest |
        Where-Object { $_.FullName -notmatch '[\\/](target|node_modules|dist)[\\/]' }
    foreach ($File in $Files) {
        $Text = [System.IO.File]::ReadAllText($File.FullName)
        foreach ($Sym in $ForbiddenSymbols) {
            if ($Text.Contains($Sym)) {
                $Violations.Add("[Source] $($File.FullName) contains forbidden symbol: $Sym")
            }
        }
    }
}

# Layer 2: Cargo.lock Transitive Crate Blacklist
$CargoLock = Join-Path $RootDir "src-tauri\Cargo.lock"
if (Test-Path $CargoLock) {
    $LockText = [System.IO.File]::ReadAllText($CargoLock)
    foreach ($Crate in $ForbiddenCrates) {
        if ($LockText -match "name\s*=\s*`"$Crate`"") {
            $Violations.Add("[Cargo.lock] Forbidden high-risk crate detected in dependency tree: $Crate")
        }
    }
}

# Layer 3: Compiled Release Binary ASCII Import String Check (if built)
$ReleaseExeDir = Join-Path $RootDir "src-tauri\target\release"
if (Test-Path $ReleaseExeDir) {
    Get-ChildItem -Path $ReleaseExeDir -Filter "*.exe" -File | ForEach-Object {
        $Bytes = [System.IO.File]::ReadAllBytes($_.FullName)
        $Ascii = [System.Text.Encoding]::ASCII.GetString($Bytes)
        foreach ($Api in @("ReadProcessMemory", "WriteProcessMemory", "CreateRemoteThread", "VirtualAllocEx", "SetWindowsHookEx", "SendInput")) {
            if ($Ascii.Contains($Api)) {
                $Violations.Add("[Binary PE] $($_.Name) imports forbidden Win32 API: $Api")
            }
        }
    }
}

if ($Violations.Count -gt 0) {
    Write-Host "[FAIL] Anti-cheat safety gate blocked $($Violations.Count) violation(s):" -ForegroundColor Red
    $Violations | ForEach-Object { Write-Host "  - $_" -ForegroundColor Red }
    exit 1
}

Write-Host "[PASS] Zero memory-read, zero hook, zero input-sim, zero admin violations." -ForegroundColor Green
exit 0
