@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title Dynamic Island RU 0.1.0 Beta Fixed 11 - Setup and Build

echo ============================================================
echo  Dynamic Island RU 0.1.0 Beta Fixed 11
echo  Python environment, dependencies and EXE build
echo ============================================================
echo.

set "PY="
where py >nul 2>nul
if not errorlevel 1 (
  py -3.13 -c "import struct,sys; raise SystemExit(0 if sys.version_info[:2] == (3,13) and struct.calcsize('P') == 8 else 1)" >nul 2>nul
  if not errorlevel 1 set "PY=py -3.13"
)
if not defined PY (
  where python >nul 2>nul
  if not errorlevel 1 (
    python -c "import struct,sys; raise SystemExit(0 if sys.version_info[:2] == (3,13) and struct.calcsize('P') == 8 else 1)" >nul 2>nul
    if not errorlevel 1 set "PY=python"
  )
)
if not defined PY (
  echo ERROR: CPython 3.13 x64 was not found.
  echo Install Python 3.13 x64 from python.org and enable the Python launcher or PATH.
  goto :fail
)

echo [1/5] Selected Python interpreter: %PY%
if not exist ".venv\Scripts\python.exe" (
  echo [2/5] Creating virtual environment...
  %PY% -m venv .venv
  if errorlevel 1 goto :fail
) else (
  echo [2/5] Existing virtual environment found.
)

echo [3/5] Updating pip, setuptools and wheel...
.venv\Scripts\python.exe -m pip install --upgrade pip setuptools wheel
if errorlevel 1 goto :fail

echo [4/5] Installing project dependencies...
.venv\Scripts\python.exe -m pip install -r requirements.txt
if errorlevel 1 goto :fail

echo [5/5] Building Windows application...
.venv\Scripts\python.exe -c "import PyInstaller, PySide6" >nul 2>nul
if errorlevel 1 (
  echo ERROR: PyInstaller or PySide6 is not installed.
  goto :fail
)
if exist build rmdir /s /q build
if exist dist rmdir /s /q dist
if exist DynamicIslandRU.spec del /q DynamicIslandRU.spec

.venv\Scripts\python.exe -m PyInstaller --noconfirm --clean --windowed --onedir --name DynamicIslandRU --add-data "qml;qml" --add-data "assets;assets" --collect-all PySide6 --hidden-import winrt.windows.media.control --hidden-import winrt.windows.foundation --hidden-import winrt.windows.media --hidden-import winrt.windows.foundation.collections --hidden-import winrt.windows.storage.streams --icon "assets\Dynamic_Island_RU.ico" main.py
if errorlevel 1 goto :fail

echo.
echo ============================================================
echo BUILD COMPLETED SUCCESSFULLY
echo EXE: dist\DynamicIslandRU\DynamicIslandRU.exe
echo Distribute the complete dist\DynamicIslandRU folder.
echo ============================================================
pause
exit /b 0

:fail
echo.
echo ============================================================
echo SETUP OR BUILD FAILED. Review the error messages above.
echo This window will remain open so the error can be read.
echo ============================================================
pause
exit /b 1
