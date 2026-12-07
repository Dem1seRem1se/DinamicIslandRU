@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title Dynamic Island RU 0.1.0 Beta Fixed 11 - Installer build

echo ============================================================
echo  Dynamic Island RU 0.1.0 Beta Fixed 11
echo  Build application and create one-file Windows installer
echo ============================================================
echo.

set "ISCC="
if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if not defined ISCC (
  where ISCC.exe >nul 2>nul
  if not errorlevel 1 for /f "delims=" %%I in ('where ISCC.exe') do if not defined ISCC set "ISCC=%%I"
)
if not defined ISCC goto :no_iscc

if not exist ".venv\Scripts\python.exe" (
  echo ERROR: Python environment was not found.
  echo Run setup_and_build.bat first, then run this script again.
  goto :fail
)
".venv\Scripts\python.exe" -c "import PyInstaller, PySide6" >nul 2>nul
if errorlevel 1 (
  echo ERROR: PyInstaller or PySide6 is missing.
  echo Run setup_and_build.bat first.
  goto :fail
)

echo [1/2] Building the application with PyInstaller...
if exist build rmdir /s /q build
if exist dist rmdir /s /q dist
if exist DynamicIslandRU.spec del /q DynamicIslandRU.spec
".venv\Scripts\python.exe" -m PyInstaller --noconfirm --clean --windowed --onedir --name DynamicIslandRU --add-data "qml;qml" --add-data "assets;assets" --collect-all PySide6 --hidden-import winrt.windows.media.control --hidden-import winrt.windows.foundation --hidden-import winrt.windows.media --hidden-import winrt.windows.foundation.collections --hidden-import winrt.windows.storage.streams --icon "assets\Dynamic_Island_RU.ico" main.py
if errorlevel 1 goto :fail

if not exist "dist\DynamicIslandRU\DynamicIslandRU.exe" (
  echo ERROR: PyInstaller output executable was not found.
  goto :fail
)

echo.
echo [2/2] Compiling the Windows installer...
"%ISCC%" "installer\DynamicIslandRU.iss"
if errorlevel 1 goto :fail

if not exist "dist-installer\DynamicIslandRU-0.1.0-Beta-Fixed-11-Setup.exe" (
  echo ERROR: Installer output file was not found.
  goto :fail
)

echo.
echo ============================================================
echo INSTALLER CREATED:
echo dist-installer\DynamicIslandRU-0.1.0-Beta-Fixed-11-Setup.exe
echo ============================================================
echo Send this single Setup.exe file to the tester.
echo The tester does not need Python or the source project.
echo User data in %%APPDATA%%\DynamicIslandRU is not removed by uninstall.
echo.
pause
exit /b 0

:no_iscc
echo ERROR: Inno Setup 6 compiler (ISCC.exe) was not found.
echo Install Inno Setup 6 on this build computer:
echo https://jrsoftware.org/isinfo.php
echo Then run build_installer.bat again.
goto :fail

:fail
echo.
echo INSTALLER BUILD FAILED. Review the error messages above.
pause
exit /b 1
