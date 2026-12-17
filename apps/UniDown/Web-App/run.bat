@echo off
cd /d "%~dp0"
if not exist .venv (
  echo Creating virtual environment...
  python -m venv .venv || goto :err
  .venv\Scripts\python -m pip install --upgrade pip
  .venv\Scripts\pip install -r requirements.txt || goto :err
)
echo Updating extractors (platforms change often)...
.venv\Scripts\pip install -q --upgrade "yt-dlp[curl-cffi]" gallery-dl
echo.
echo  UNIDOWN running at http://localhost:8001
echo.
.venv\Scripts\python -m uvicorn app.main:app --host 0.0.0.0 --port 8001
goto :eof
:err
echo Setup failed.
pause
