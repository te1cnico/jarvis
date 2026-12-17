@echo off
chcp 65001 >nul
cd /d "%~dp0"
if not exist target\release\ouvir.exe (
  echo Falta compilar. Rode antes: cargo build --release
  pause
  exit /b 1
)
set DEST=%~dp0Jarvis-portatil
echo Criando %DEST% ...
if not exist "%DEST%" mkdir "%DEST%"
copy /y target\release\ouvir.exe "%DEST%\" >nul
copy /y target\release\jarvis.exe "%DEST%\" >nul
copy /y target\release\janela.exe "%DEST%\" >nul
copy /y portatil\*.bat "%DEST%\" >nul
copy /y portatil\*.ps1 "%DEST%\" >nul
robocopy data "%DEST%\data" /E /NFL /NDL /NJH /NJS >nul
if exist whisper robocopy whisper "%DEST%\whisper" /E /NFL /NDL /NJH /NJS >nul
if exist piper robocopy piper "%DEST%\piper" /E /NFL /NDL /NJH /NJS >nul
echo.
echo Pronto! Copie a pasta Jarvis-portatil para o outro PC (pendrive, por exemplo).
echo No outro PC, dê dois cliques em Jarvis-voz.bat.
pause
