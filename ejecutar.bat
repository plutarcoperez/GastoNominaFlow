@echo off
setlocal enabledelayedexpansion
chcp 65001 >nul
title GastoNominaFlow - Ejecutar

rem Trabaja siempre desde la carpeta del .bat
cd /d "%~dp0"

echo ==========================================
echo    GastoNominaFlow - Iniciando aplicacion
echo ==========================================
echo.

rem --- Modo de ejecucion (por defecto: desarrollo) ---
set "MODE=%~1"
if "%MODE%"=="" set "MODE=dev"

rem --- Verificar requisitos ---
where npm >nul 2>nul
if errorlevel 1 (
  echo [ERROR] No se encontro "npm".
  echo         Instala Node.js 18 o superior desde https://nodejs.org
  echo.
  pause
  exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo [ERROR] No se encontro "cargo" ^(Rust^).
  echo         Instala Rust desde https://rustup.rs
  echo.
  pause
  exit /b 1
)

rem --- Dependencias del frontend ---
if not exist "node_modules" (
  echo [1/3] Instalando dependencias del frontend ^(npm install^)...
  call npm install
  if errorlevel 1 (
    echo.
    echo [ERROR] "npm install" fallo. Revisa tu conexion a internet.
    echo.
    pause
    exit /b 1
  )
) else (
  echo [1/3] Dependencias del frontend: OK
)

rem --- Archivo de configuracion .env ---
if not exist ".env" (
  if exist ".env.example" (
    echo [2/3] Creando .env a partir de .env.example...
    copy /Y ".env.example" ".env" >nul
  ) else (
    echo [2/3] Sin .env.example, se usaran los valores por defecto.
  )
) else (
  echo [2/3] Archivo .env: OK
)

rem --- Compilar y lanzar ---
echo [3/3] Ejecutando en modo "%MODE%"...
echo       ^(la primera vez puede tardar varios minutos: Rust compila todo^)
echo.

if /I "%MODE%"=="build" (
  call npm run tauri:build
) else if /I "%MODE%"=="exe" (
  call "%~dp0compilar.bat" run
) else if /I "%MODE%"=="web" (
  echo Abre http://localhost:1422 en el navegador.
  call npm run dev
) else (
  call npm run tauri:dev
)

set "EXITCODE=%ERRORLEVEL%"
echo.
if not "%EXITCODE%"=="0" (
  echo [ERROR] La aplicacion termino con codigo %EXITCODE%.
  echo         Revisa los mensajes anteriores para ver el detalle.
) else (
  echo Aplicacion cerrada correctamente.
)
echo.
pause
endlocal
