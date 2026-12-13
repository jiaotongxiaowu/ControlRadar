@echo off
setlocal
cd /d "%~dp0"

echo [ControlRadar] Building the latest release...
call npm run tauri build -- --no-bundle
if errorlevel 1 goto :error

echo [ControlRadar] Launching...
start "" "%~dp0src-tauri\target\release\controlradar.exe"
exit /b 0

:error
echo.
echo [ControlRadar] Build failed. See the messages above.
pause
exit /b 1
