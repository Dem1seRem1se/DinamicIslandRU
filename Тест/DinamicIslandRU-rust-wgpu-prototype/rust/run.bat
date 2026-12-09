@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
    echo Rust toolchain not found. Install Rust from https://rustup.rs/
    pause
    exit /b 1
)

cargo run
pause
