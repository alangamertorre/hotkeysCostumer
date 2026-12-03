@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0instalar_inicio.ps1"
if errorlevel 1 (
    echo.
    echo No se pudo instalar. Comprueba que el EXE y data.json estan en esta carpeta.
    pause
    exit /b 1
)
echo.
echo Instalado hotkeys Costumer. Puedes cerrar esta ventana.
pause
