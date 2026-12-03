@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0instalar_inicio.ps1" -Uninstall
if errorlevel 1 (
    echo.
    echo No se pudo quitar el inicio automatico.
    pause
    exit /b 1
)
echo.
echo Inicio automatico desactivado.
echo ------------------------------
echo Borrando Programa.

cd ../
rmdir /s "dist"

exit
