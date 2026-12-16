@echo off
cd /d "%~dp0"
title Jarvis (sempre ouvindo)
target\release\ouvir.exe --sempre
pause
