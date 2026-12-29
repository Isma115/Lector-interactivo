@echo off
setlocal
cd /d "%~dp0" || exit /b 1
cargo run --locked --release --bin LectorInteractivo -- %*
if errorlevel 1 (
  echo ERROR: no se pudo compilar o ejecutar el lector.
  pause
  exit /b 1
)
endlocal
