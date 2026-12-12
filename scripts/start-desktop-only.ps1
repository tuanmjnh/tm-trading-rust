#Requires -Version 5.1
<#
.SYNOPSIS
    Launches TM Trading Desktop Control Center only.
.DESCRIPTION
    Connects Desktop UI to an already-running Management API server.
    Validates WebView2 runtime and required local tokens before launch.
#>

[CmdletBinding()]
param(
    [string]$EnvFile = "",
    [string]$ApiUrl = "",
    [string]$Locale = ""
)

$ErrorActionPreference = "Stop"

$scriptDir = $PSScriptRoot
if (Test-Path (Join-Path $scriptDir "lib\runtime.ps1")) {
    $scriptsDir = $scriptDir
    $rootDir = (Resolve-Path (Join-Path $scriptDir "..")).Path
} elseif (Test-Path (Join-Path $scriptDir "scripts\lib\runtime.ps1")) {
    $scriptsDir = Join-Path $scriptDir "scripts"
    $rootDir = $scriptDir
} else {
    $scriptsDir = Join-Path $scriptDir "scripts"
    $rootDir = (Resolve-Path (Join-Path $scriptDir "..")).Path
}

. (Join-Path $scriptsDir "lib\load-env.ps1")
. (Join-Path $scriptsDir "lib\runtime.ps1")
. (Join-Path $scriptsDir "lib\preflight.ps1")

$ExitConfig = $script:TmEnvExitConfiguration
$ExitError = $script:TmRuntimeExitError

# Locate binaries
if (Test-Path (Join-Path $rootDir "bin\tm-trading-desktop.exe")) {
    $binDir = Join-Path $rootDir "bin"
} elseif (Test-Path (Join-Path $rootDir "target\release\tm-trading-desktop.exe")) {
    $binDir = Join-Path $rootDir "target\release"
} elseif (Test-Path (Join-Path $rootDir "target\debug\tm-trading-desktop.exe")) {
    $binDir = Join-Path $rootDir "target\debug"
} else {
    $binDir = Join-Path $rootDir "bin"
}

$desktopExe = Join-Path $binDir "tm-trading-desktop.exe"
if (-not (Test-Path $desktopExe)) {
    Write-Host "[ERROR] Desktop executable not found: $desktopExe" -ForegroundColor Red
    exit $ExitError
}

# Load configuration
$loaded = Import-TmEnv -EnvFile $EnvFile -BaseDirectory $rootDir
if ($loaded.Found) {
    Write-Host "[INFO] Loaded environment from $($loaded.Path)" -ForegroundColor Green
}

Set-TmDefault "TM_TRADING_API_URL" "http://127.0.0.1:8787"
Set-TmDefault "TM_TRADING_LOCAL_API_SUBJECT" "local-operator"
Set-TmDefault "TM_LOG_FORMAT" "compact"
Set-TmDefault "RUST_LOG" "info,tm_trading_desktop=info"

if ($ApiUrl -ne "") {
    $env:TM_TRADING_API_URL = $ApiUrl
}
$effectiveApiUrl = $env:TM_TRADING_API_URL

if ($Locale -ne "") {
    $loc = $Locale.Trim().ToLowerInvariant()
    if ($loc -notin @("en", "en-us", "vi", "vi-vn")) {
        Write-Error "Invalid -Locale '$Locale'. Expected en, en-us, vi, or vi-vn."
        exit $ExitConfig
    }
    $env:TM_TRADING_LOCALE = $loc
} else {
    Set-TmDefault "TM_TRADING_LOCALE" "vi"
}

# Verify local API token
$missingTokens = Test-TmEnvMissing -Names @("TM_TRADING_LOCAL_API_TOKEN")
if ($missingTokens.Count -gt 0) {
    Write-Host "[ERROR] TM_TRADING_LOCAL_API_TOKEN is not set. Define it in .env or the environment." -ForegroundColor Red
    exit $ExitConfig
}

# Verify WebView2 runtime
$wv2 = Get-TmWebView2Version
if ($wv2 -eq "") {
    Write-Host "[ERROR] Microsoft Edge WebView2 Evergreen Runtime was not detected." -ForegroundColor Red
    Write-Host "        Download bootstrapper from: https://go.microsoft.com/fwlink/p/?LinkId=2124703" -ForegroundColor Yellow
    exit $ExitError
}
$major = Get-TmVersionMajor -Version $wv2
if ($major -lt $script:TmMinimumWebView2Major) {
    Write-Host "[ERROR] Installed WebView2 version $wv2 is below minimum requirement ($($script:TmMinimumWebView2Major))." -ForegroundColor Red
    exit $ExitError
}
Write-Host "[INFO] WebView2 Runtime: v$wv2 (PASS)" -ForegroundColor Green

# Check API liveness
$probe = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health/liveness"
if ($probe.Ok -and $probe.StatusCode -eq 200) {
    Write-Host "[INFO] Connected to Management API at $effectiveApiUrl" -ForegroundColor Green
} else {
    Write-Host "[WARN] Management API at $effectiveApiUrl did not respond to liveness probe." -ForegroundColor Yellow
    Write-Host "       Desktop will start, but operations may fail until the API is online." -ForegroundColor Yellow
}

Write-Host "[INFO] Launching TM Trading Desktop Control Center..." -ForegroundColor Cyan
# PassThru makes the reported PID match the process actually started; an exit code of 0 here
# means the launch succeeded, not that the Control Center is ready. The POSIX twin uses
# exec, so the same PID continues as the Desktop.
$desktopProcess = Start-Process -FilePath $desktopExe -WorkingDirectory $rootDir -PassThru
if (-not $desktopProcess) {
    Write-Host "[ERROR] Desktop launch did not return a process." -ForegroundColor Red
    exit $ExitError
}
Write-Host "[PASS] TM Trading Desktop Control Center launched (PID $($desktopProcess.Id))." -ForegroundColor Green
exit 0
