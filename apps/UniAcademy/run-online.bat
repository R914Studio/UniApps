@echo off
rem Starts the UniAcademy web page on this PC, connected to the online backend
rem (Convex, production). Your real academy data lives there.
cd /d "%~dp0"
if not exist node_modules call npm install
if not exist Web-App\.env.online.local (
  echo Missing Web-App\.env.online.local with the online backend address.
  pause
  exit /b 1
)
start "UniAcademy (online)" cmd /k npx vite Web-App --mode online --port 5281 --open
