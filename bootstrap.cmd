@echo off
setlocal
cd /d "%~dp0"

echo ============================================================================
echo  HexTactics Windows Bootstrap (Unblocking scripts ^& running environment check)
echo ============================================================================

powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -Path '%~dp0' -Recurse -File | Unblock-File -ErrorAction SilentlyContinue"

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\setup-windows.ps1" %*
if errorlevel 1 (
    echo.
    echo [WARN] Setup reported missing dev tools or network warning. See output above.
    pause
    exit /b 1
)

echo.
echo [READY] Quick Windows Pre-Flight Tests You Can Run Right Now:
echo   1. Simulated Card TestBench : powershell -ExecutionPolicy Bypass -File scripts\open-card-testbench.ps1
echo   2. Vision ROI + WinRT OCR   : powershell -ExecutionPolicy Bypass -File scripts\test-vision-roi.ps1 -CaptureTarget TestBench
echo   3. Live 2999 Game Probe     : powershell -ExecutionPolicy Bypass -File scripts\probe-liveclient.ps1 -Watch
echo   4. Offline 2999 Mock Server : powershell -ExecutionPolicy Bypass -File scripts\mock-liveclient.ps1 -Scenario grayscreen_1650g
echo.
pause
