@echo off
setlocal
set "PORTABLE_EXE=%~dp0dist-windows\HexTactics-Portable\hextactics.exe"
set "RELEASE_EXE=%~dp0src-tauri\target\release\hextactics.exe"

if exist "%PORTABLE_EXE%" (
    start "" "%PORTABLE_EXE%"
    exit /b 0
)

if exist "%RELEASE_EXE%" (
    start "" "%RELEASE_EXE%"
    exit /b 0
)

echo [HexTactics] No release binary found. Running Windows pre-flight and build...
powershell -ExecutionPolicy Bypass -File "%~dp0scripts\deploy-windows.ps1"
if errorlevel 1 (
    echo [HexTactics] Build failed. Press any key to exit.
    pause >nul
    exit /b 1
)

if exist "%PORTABLE_EXE%" (
    start "" "%PORTABLE_EXE%"
)
endlocal
