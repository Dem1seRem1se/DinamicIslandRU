@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

echo ================================================
echo   Dynamic Island RU - Rust / WGPU Prototype
echo ================================================
echo.

where cargo >nul 2>nul
if errorlevel 1 (
    echo Rust toolchain not found.
    echo Install Rust from https://rustup.rs/ and reopen this terminal.
    pause
    exit /b 1
)

echo Rust toolchain:
rustc --version
cargo --version
echo.

echo Checking the project...
cargo check
if errorlevel 1 (
    echo.
    echo Cargo check failed.
    pause
    exit /b 1
)

echo.
echo Building release version...
cargo build --release
if errorlevel 1 (
    echo.
    echo Release build failed.
    pause
    exit /b 1
)

echo.
echo Build completed:
echo %CD%\target\release\dynamic-island-ru.exe
pause
