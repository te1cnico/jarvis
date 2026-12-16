@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "ORIGEM=%USERPROFILE%\.ollama\models"
set "PACOTE=%~dp0Jarvis-portatil"
if not exist "%ORIGEM%" goto semmodelos
if not exist "%PACOTE%" goto sempacote
echo Copiando os modelos de IA para o pacote. Podem ser varios GB, aguarde...
robocopy "%ORIGEM%" "%PACOTE%\modelos-ollama" /E /NFL /NDL /NJH /NJS >nul
echo.
echo Pronto! A pasta Jarvis-portatil agora leva a IA local.
echo No outro PC: 1) instale o Ollama  2) rode Instalar-IA-local.bat  3) abra o Jarvis.
pause
exit /b 0

:semmodelos
echo Nao achei os modelos do Ollama em %ORIGEM%
echo Instale o Ollama e rode antes: ollama pull qwen2.5:3b
pause
exit /b 1

:sempacote
echo Falta criar o pacote. Rode antes: Criar-pacote-portatil.bat
pause
exit /b 1
