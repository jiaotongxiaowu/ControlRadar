@echo off
setlocal
cd /d "%~dp0"

where npm >nul 2>nul
if errorlevel 1 (
    echo [ControlRadar] npm not found. Please install Node.js 20+ first.
    goto :error
)

if not exist "node_modules" (
    echo [ControlRadar] Installing dependencies. This may take a few minutes...
    call npm install
    if errorlevel 1 goto :error
)

echo [ControlRadar] Building latest source and launching...
call npm run app:dev
if errorlevel 1 goto :error
exit /b 0

:error
echo.
echo [ControlRadar] Startup failed. See the messages above.
pause
exit /b 1
