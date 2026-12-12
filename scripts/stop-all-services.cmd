@echo off
setlocal
cd /d "%~dp0"

if exist "%~dp0scripts\stop-all-services.ps1" (
    set "TARGET_PS1=%~dp0scripts\stop-all-services.ps1"
) else (
    set "TARGET_PS1=%~dp0stop-all-services.ps1"
)

powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%TARGET_PS1%" %*
exit /b %ERRORLEVEL%
