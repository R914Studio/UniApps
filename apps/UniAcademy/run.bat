@echo off
rem Starts UniAcademy on this PC: the local backend and the web page.
cd /d "%~dp0"
set CONVEX_AGENT_MODE=anonymous
if not exist node_modules call npm install
start "UniAcademy backend" cmd /k "cd Backend && npx convex dev"
timeout /t 6 /nobreak >nul
start "UniAcademy web page" cmd /k npx vite Web-App --open
