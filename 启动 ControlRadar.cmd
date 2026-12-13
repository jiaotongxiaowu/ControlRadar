@echo off
setlocal
cd /d "%~dp0"

set "APP=%~dp0src-tauri\target\release\controlradar.exe"
if not exist "%APP%" (
    echo [ControlRadar] Release build not found.
    echo Run "Update and Start ControlRadar.cmd" to build it first.
    pause
    exit /b 1
)

start "" "%APP%"
exit /b 0
