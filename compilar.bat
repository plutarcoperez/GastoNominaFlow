@echo off
setlocal
chcp 65001 >nul
cd /d "%~dp0"

echo.
echo === Compilando GastoNominaFlow (solo ejecutable) ===
echo.

call npm run compilar
if errorlevel 1 (
  echo.
  echo [ERROR] Fallo la compilacion.
  pause
  exit /b 1
)

set "SALIDA=salidas\GastoNominaFlow.exe"
if not exist "salidas" mkdir "salidas"

copy /Y "src-tauri\target\release\gastominaflow.exe" "%SALIDA%" >nul
if errorlevel 1 (
  echo.
  echo [ERROR] No se pudo copiar el ejecutable.
  echo Cierra la app si esta abierta y vuelve a intentar.
  pause
  exit /b 1
)

echo.
echo Listo: %SALIDA%
echo.

if /i "%~1"=="run" (
  start "" "%SALIDA%"
  exit /b 0
)

choice /c SN /n /m "Abrir la app ahora? (S/N) "
if errorlevel 2 exit /b 0
start "" "%SALIDA%"
exit /b 0
