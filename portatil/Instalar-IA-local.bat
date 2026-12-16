@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "DESTINO=%USERPROFILE%\.ollama\models"
where ollama >nul 2>nul
if errorlevel 1 goto semollama
if not exist "%~dp0modelos-ollama" goto semmodelos
if not exist "%DESTINO%" mkdir "%DESTINO%"
echo Copiando os modelos de IA para este PC. Pode demorar, aguarde...
robocopy "%~dp0modelos-ollama" "%DESTINO%" /E /NFL /NDL /NJH /NJS >nul
echo.
echo Pronto! Para conferir, abra o terminal e rode: ollama list
pause
exit /b 0

:semollama
echo O Ollama ainda nao esta instalado neste PC.
echo Instale em https://ollama.com/download/windows, feche e abra este arquivo de novo.
pause
exit /b 1

:semmodelos
echo Nao encontrei a pasta modelos-ollama junto com este arquivo.
echo Se o PC tem internet, basta rodar no terminal: ollama pull qwen2.5:3b
pause
exit /b 1
