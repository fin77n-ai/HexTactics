@echo off
setlocal
cd /d "%~dp0"

echo ============================================================================
echo  Running HexTactics End-to-End Windows Hardware ^& OCR Smoke Test ...
echo ============================================================================

powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -Path '%~dp0' -Recurse -File | Unblock-File -ErrorAction SilentlyContinue"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\test-windows-smoke.ps1"

echo.
pause
