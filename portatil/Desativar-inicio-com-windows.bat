@echo off
chcp 65001 >nul
set "JARVIS_ATALHO=%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Jarvis.lnk"
if not exist "%JARVIS_ATALHO%" goto nao
del "%JARVIS_ATALHO%"
if exist "%JARVIS_ATALHO%" goto falhou
echo.
echo Pronto! O Jarvis NAO abre mais sozinho com o Windows.
echo Se ele estiver aberto agora, feche a janela dele.
pause
exit /b 0

:nao
echo O Jarvis nao estava configurado para iniciar com o Windows. Nada a fazer.
pause
exit /b 0

:falhou
echo Nao consegui apagar o atalho. Apague manualmente: Win+R, digite shell:startup
echo e exclua o arquivo Jarvis.
pause
exit /b 1
