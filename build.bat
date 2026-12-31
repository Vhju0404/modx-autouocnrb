@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "C:\Tools\mingw64\bin" set "PATH=C:\Tools\mingw64\bin;%PATH%"

set "UP_ESC=%USERPROFILE:\=\\%"
set "CD_ESC=%CD:\=\\%"
set "RF_CFG=target.x86_64-pc-windows-gnu.rustflags=[\"-C\",\"link-self-contained=yes\",\"--remap-path-prefix=%UP_ESC%=/u\",\"--remap-path-prefix=%CD_ESC%=/src\"]"

echo === [1/4] Frontend JS Syntax Check ===
for %%F in (frontend\js\*.js) do (
    node --check "%%F" || exit /b 1
)

echo === [2/4] Workspace Tests (rustc 1.77.2) ===
cargo +1.77.2 test --workspace --config "%RF_CFG%"
if errorlevel 1 exit /b 1

echo === [3/4] Release Build (Win Server 2012 R2 - Win 11, pure msvcrt.dll) ===
cargo +1.77.2 build --release --workspace --config "%RF_CFG%"
if errorlevel 1 exit /b 1

if not exist "game" mkdir "game"
if not exist "data\shared" mkdir "data\shared"
copy /Y "target\release\ModX_HTeam_AutoUocNRB.exe" "ModX_HTeam_AutoUocNRB.exe" >nul
copy /Y "target\release\update.exe" "update.exe" >nul
copy /Y "target\release\nro-nrb-swarm.exe" "game\nro-nrb-swarm.exe" >nul
copy /Y "target\release\nro-nrb-client.exe" "game\nro-nrb-client.exe" >nul

if exist "..\auto-win-dt\data\shared\vj^n^ritem1.rs" (
    copy /Y "..\auto-win-dt\data\shared\vj^n^ritem1.rs" "data\shared\vj^n^ritem1.rs" >nul
)
if exist "..\Client-Game nro\nro-client-v250-base\assets\files" (
    robocopy "..\Client-Game nro\nro-client-v250-base\assets" "game\assets" /E /NFL /NDL /NJH /NJS /NC /NS /XO >nul
    if errorlevel 8 (
        echo [ERROR] Failed to sync game\assets from Client-Game nro\nro-client-v250-base\assets
        exit /b 1
    )
)

echo === [4/4] Win2012R2 DLL Import Audit (objdump) ===
where objdump >nul 2>&1
if errorlevel 1 (
    echo [WARN] objdump not found on PATH; skipping DLL audit!
    exit /b 0
)
for %%F in ("ModX_HTeam_AutoUocNRB.exe" "update.exe" "game\nro-nrb-swarm.exe" "game\nro-nrb-client.exe") do (
    objdump -p %%F | findstr /I "api-ms-win- ProcessPrng bcryptprimitives WaitOnAddress" >nul
    if not errorlevel 1 (
        echo [ERROR] %%F contains non-Win2012R2 import!
        exit /b 1
    )
    echo [OK] %%F - Pure Win2012R2+ msvcrt.dll clean!
)

echo === BUILD COMPLETE ===
exit /b 0
