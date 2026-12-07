@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title Dynamic Island RU 0.1.0 Beta Fixed 11 - EXE build
if not exist ".venv\Scripts\python.exe" (
  echo ERROR: Run install.bat first.
  pause
  exit /b 1
)
.venv\Scripts\python.exe -c "import PyInstaller, PySide6" >nul 2>nul
if errorlevel 1 (
  echo ERROR: PyInstaller or PySide6 is missing. Run install.bat again.
  pause
  exit /b 1
)
if exist build rmdir /s /q build
if exist dist rmdir /s /q dist
if exist DynamicIslandRU.spec del /q DynamicIslandRU.spec
.venv\Scripts\python.exe -m PyInstaller --noconfirm --clean --windowed --onedir --name DynamicIslandRU --add-data "qml;qml" --add-data "assets;assets" --collect-all PySide6 --hidden-import winrt.windows.media.control --hidden-import winrt.windows.foundation --hidden-import winrt.windows.media --hidden-import winrt.windows.foundation.collections --hidden-import winrt.windows.storage.streams --icon "assets\Dynamic_Island_RU.ico" main.py
if errorlevel 1 goto :fail
echo.
echo Build completed: dist\DynamicIslandRU\DynamicIslandRU.exe
echo Copy the entire DynamicIslandRU folder when distributing the app.
pause
exit /b 0
:fail
echo.
echo EXE build failed. Review the PyInstaller output above.
pause
exit /b 1
