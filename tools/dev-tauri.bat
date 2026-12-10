@echo off
setlocal

cd /d "%~dp0\.."
set "CARGO_HOME=%USERPROFILE%\.cargo"
set "CARGO_TARGET_DIR=F:\.cargo-target\shared"
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;%PATH%"

call C:\nvm4w\nodejs\npx.cmd pnpm@10.27.0 tauri dev --config src-tauri\tauri.dev.conf.json
