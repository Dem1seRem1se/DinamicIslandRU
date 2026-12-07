@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title Dynamic Island RU - Install
set "PY="
where py >nul 2>nul
if not errorlevel 1 (
  py -3.13 -c "import sys; raise SystemExit(0 if sys.version_info[:2] == (3,13) else 1)" >nul 2>nul
  if not errorlevel 1 set "PY=py -3.13"
)
if not defined PY (
  where python >nul 2>nul
  if not errorlevel 1 (
    python -c "import sys; raise SystemExit(0 if sys.version_info[:2] == (3,13) else 1)" >nul 2>nul
    if not errorlevel 1 set "PY=python"
  )
)
if not defined PY (
  echo ERROR: Python 3.13 x64 was not found.
  echo Install Python 3.13 from python.org and enable the Python launcher or PATH.
  pause
  exit /b 1
)
echo Using interpreter: %PY%
if not exist ".venv\Scripts\python.exe" (
  %PY% -m venv .venv
  if errorlevel 1 goto :fail
)
.venv\Scripts\python.exe -m pip install --upgrade pip setuptools wheel
if errorlevel 1 goto :fail
.venv\Scripts\python.exe -m pip install -r requirements.txt
if errorlevel 1 goto :fail
echo.
echo Installation completed successfully.
echo Run run.bat to start the application.
pause
exit /b 0
:fail
echo.
echo Installation failed. See the error above.
echo Check internet access and confirm Python 3.13 x64 is installed.
pause
exit /b 1
