@echo off
setlocal
REM Remove WinLibs MinGW from PATH if present to avoid ld.exe space-in-path issue
set "NEW_PATH="
for %%A in ("%PATH:;=";"%") do (
    echo %%~A | findstr /I "WinLibs" >nul
    if errorlevel 1 (
        if defined NEW_PATH (
            set "NEW_PATH=!NEW_PATH!;%%~A"
        ) else (
            set "NEW_PATH=%%~A"
        )
    )
)
cargo run --release
