@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "JARVIS_ALVO=%~dp0Jarvis-sempre.bat"
set "JARVIS_PASTA=%~dp0"
set "JARVIS_ATALHO=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Jarvis.lnk"
if not exist "%JARVIS_ALVO%" goto semarquivo
powershell -NoProfile -Command "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:JARVIS_ATALHO); $s.TargetPath=$env:JARVIS_ALVO; $s.WorkingDirectory=$env:JARVIS_PASTA; $s.WindowStyle=7; $s.Description='Jarvis sempre ouvindo'; $s.Save()"
if not exist "%JARVIS_ATALHO%" goto falhou
echo.
echo Pronto! O Jarvis vai abrir sozinho (minimizado) quando voce entrar no Windows.
echo Para testar agora, reinicie o PC.
echo Para desativar, rode Desativar-inicio-com-windows.bat
pause
exit /b 0

:semarquivo
echo Nao encontrei o Jarvis-sempre.bat nesta pasta.
echo Coloque este arquivo na mesma pasta do Jarvis-sempre.bat e rode de novo.
pause
exit /b 1

:falhou
echo Nao consegui criar o atalho. Faca manualmente: aperte Win+R, digite shell:startup
echo e crie nessa pasta um atalho para o Jarvis-sempre.bat.
pause
exit /b 1
