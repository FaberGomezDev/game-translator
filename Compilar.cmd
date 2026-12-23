@echo off
cd /d "%~dp0"
cargo build --release --locked
if errorlevel 1 (echo Error de compilacion. & pause & exit /b 1)
echo Listo: target\release\game-translator.exe
pause
