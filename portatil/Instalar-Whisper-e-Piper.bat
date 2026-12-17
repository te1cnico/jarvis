@echo off
cd /d "%~dp0"
title Instalar Whisper e Piper
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Instalar-Whisper-e-Piper.ps1"
echo.
pause
