#Requires -Version 5.1
<#
.SYNOPSIS
    Starts TM Trading Management API, Host Agent, and Desktop Control Center.
.DESCRIPTION
    Packaged and local entry point for starting all TM Trading services in
    deterministic order:
      1. Load and validate configuration from .env using canonical loader.
      2. Run preflight checks (binaries, directories, GPUI desktop renderer, MongoDB).
      3. Start Management API with TM_TRADING_STORE=mongodb.
      4. Wait for GET /api/v1/health to return HTTP 200.
      5. Start Host Agent with --api-url <url> --start all.
      6. Wait for Agent heartbeat and service snapshots.
      7. Launch Desktop Control Center.
#>

[CmdletBinding()]
param(
    [string]$EnvFile = "",
    [string]$ApiUrl = "",
    [string]$Locale = "",
    [switch]$AllowDegradedStart = $false,
    [switch]$NoDesktop = $false
)

$ErrorActionPreference = "Stop"

# 1. Resolve paths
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

# Source canonical libraries
. (Join-Path $scriptsDir "lib\load-env.ps1")
. (Join-Path $scriptsDir "lib\runtime.ps1")
. (Join-Path $scriptsDir "lib\preflight.ps1")

$ExitConfig = $script:TmEnvExitConfiguration
$ExitError = $script:TmRuntimeExitError

# 2. Locate binaries and directories
if (Test-Path (Join-Path $rootDir "bin\tm-trading-management-api.exe")) {
    $binDir = Join-Path $rootDir "bin"
} elseif (Test-Path (Join-Path $rootDir "target\release\tm-trading-management-api.exe")) {
    $binDir = Join-Path $rootDir "target\release"
} elseif (Test-Path (Join-Path $rootDir "target\debug\tm-trading-management-api.exe")) {
    $binDir = Join-Path $rootDir "target\debug"
} else {
    $binDir = Join-Path $rootDir "bin"
}

$dataDir = Join-Path $rootDir "data"
if (-not (Test-Path $dataDir)) {
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
}
$logDir = Initialize-TmLogDirectory (Join-Path $rootDir "logs")

# 3. Load configuration, then resolve the Agent directories.
# TM_WORKER_DIR and TM_AGENT_STATE_DIR may come from .env, so neither is resolved before
# the load. The state directory must not live inside the bin directory.
$loaded = Import-TmEnv -EnvFile $EnvFile -BaseDirectory $rootDir
if ($loaded.Found) {
    Write-Host "[INFO] Loaded environment from $($loaded.Path)" -ForegroundColor Green
} else {
    Write-Host "[INFO] No .env file found; using process environment and safe defaults." -ForegroundColor Yellow
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  TM Trading Desktop & Services - Launcher" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "[INFO] Root directory:   $rootDir"
Write-Host "[INFO] Binary directory: $binDir"
Write-Host "[INFO] Log directory:    $logDir"

$agentDirs = Get-TmAgentDirectories -WorkerDirectory "" -StateDirectory "" `
    -DefaultWorkerDirectory $binDir -DefaultStateDirectory (Join-Path $dataDir "agent")
if (-not (Test-Path $agentDirs.State)) {
    New-Item -ItemType Directory -Force -Path $agentDirs.State | Out-Null
}
Write-Host "[INFO] State directory:  $($agentDirs.State)"

# Set safe defaults
Set-TmDefault "TM_TRADING_API_BIND" "127.0.0.1:8787"
Set-TmDefault "TM_TRADING_API_URL" "http://127.0.0.1:8787"
Set-TmDefault "TM_TRADING_LOCAL_API_SUBJECT" "local-operator"
Set-TmDefault "TM_TRADING_STORE" "mongodb"
Set-TmDefault "TM_DATABASE_URI" "mongodb://127.0.0.1:27017"
Set-TmDefault "TM_DATABASE_NAME" "tm-trading-rust"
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

# Validate required tokens
$requiredTokens = @("TM_TRADING_LOCAL_API_TOKEN", "TM_TRADING_AGENT_TOKEN")
$missingTokens = Test-TmEnvMissing -Names $requiredTokens
if ($missingTokens.Count -gt 0) {
    foreach ($m in $missingTokens) {
        Write-Host "[ERROR] $m is not set. Define it in .env or the environment." -ForegroundColor Red
    }
    Write-Host "[INFO] Copy .env.example to .env and configure the required tokens." -ForegroundColor Yellow
    exit $ExitConfig
}

# Validate storage setting
if ($env:TM_TRADING_STORE -ne "mongodb") {
    Write-Host "[ERROR] TM_TRADING_STORE is '$($env:TM_TRADING_STORE)'. Packaged runtime requires 'mongodb'." -ForegroundColor Red
    exit $ExitConfig
}

# 4. Preflight verification
Write-Host "`n[1/5] Running runtime preflight checks..." -ForegroundColor Yellow
$needsDesktop = -not $NoDesktop
$preflightResults = Invoke-TmPreflight -BinDirectory $binDir -DataDirectory $dataDir -LogDirectory $logDir -NeedsDesktop $needsDesktop

$hasFail = $false
foreach ($row in $preflightResults) {
    $color = switch ($row.Status) {
        "PASS" { "Green" }
        "WARN" { "Yellow" }
        "FAIL" { "Red" }
        default { "Gray" }
    }
    Write-Host "  [$($row.Status)] $($row.Check): $($row.Detail)" -ForegroundColor $color
    if ($row.Status -eq "FAIL") {
        $hasFail = $true
    }
}

if ($hasFail) {
    Write-Host "[ERROR] Preflight checks failed. Fix the issues above before starting." -ForegroundColor Red
    exit $ExitError
}

# Check MongoDB connectivity. The endpoint is reported as host and port only: a storage
# URI carries its credential between the scheme and the host, and no diagnostic here prints it.
$endpoint = Get-TmUriEndpoint -Uri (Get-TmEnvValue -Name "TM_DATABASE_URI" -Default "")
if ($null -ne $endpoint -and $endpoint.Host -ne "") {
    $parsedPort = 0
    if (-not [int]::TryParse($endpoint.Port, [ref]$parsedPort) -or $parsedPort -le 0) {
        # A storage URI with no port means the driver default, not an unknown endpoint.
        $parsedPort = 27017
    }
    if (Test-TmTcpEndpoint -HostName $endpoint.Host -Port $parsedPort -TimeoutMs 3000) {
        Write-Host "  [PASS] MongoDB reachable at $($endpoint.Host):$parsedPort" -ForegroundColor Green
    } else {
        Write-Host "  [WARN] MongoDB at $($endpoint.Host):$parsedPort refused the connection or did not answer in time." -ForegroundColor Yellow
        Write-Host "         The Management API confirms storage readiness on startup." -ForegroundColor Yellow
    }
} else {
    Write-Host "  [UNKNOWN] TM_DATABASE_URI has no host to probe on this host." -ForegroundColor Gray
}

# 5. Start or connect to Management API
Write-Host "`n[2/5] Checking Management API..." -ForegroundColor Yellow
$apiExe = Join-Path $binDir "tm-trading-management-api.exe"
$apiAlreadyRunning = $false
$apiProcess = $null

$liveProbe = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health/liveness"
if ($liveProbe.Ok -and $liveProbe.StatusCode -eq 200) {
    $apiAlreadyRunning = $true
    Write-Host "[INFO] Management API is already running at $effectiveApiUrl (HTTP 200)" -ForegroundColor Green
} else {
    Write-Host "[INFO] Starting Management API in background..." -ForegroundColor Yellow
    $apiProcess = Start-TmOwnedProcess -FilePath $apiExe -WorkingDirectory $rootDir -LogDirectory $logDir -LogName "api" -Detach $true
    Write-Host "[INFO] Management API started with PID $($apiProcess.Id)"

    Write-Host "[INFO] Waiting for API readiness at $effectiveApiUrl/api/v1/health..."
    $apiWait = Wait-TmApiHealth -ApiUrl $effectiveApiUrl -ProcessId $apiProcess.Id -Attempts 40
    if (-not $apiWait.Healthy) {
        Write-Host "[ERROR] Management API failed to become ready (status: $($apiWait.Reason), code: $($apiWait.StatusCode))" -ForegroundColor Red
        if ($apiWait.LivenessOk) {
            Write-Host "[ERROR] The API process is alive but its storage is not ready (HTTP $($apiWait.StatusCode))." -ForegroundColor Red
            Write-Host "[ERROR] Check that MongoDB answers the host and port named by TM_DATABASE_URI." -ForegroundColor Red
        }
        $logPaths = Get-TmLogPaths -Directory $logDir -Name "api"
        Write-Host "[ERROR] Inspect log output at: $($logPaths.Stderr)" -ForegroundColor Yellow
        Stop-TmOwnedProcess -Process $apiProcess -Label "Management API"
        exit $ExitError
    }
    Write-Host "[PASS] Management API is healthy (HTTP 200)" -ForegroundColor Green
}

# 6. Start Host Agent
Write-Host "`n[3/5] Starting Host Agent..." -ForegroundColor Yellow
$agentExe = Join-Path $binDir "tm-trading-agent.exe"
$env:TM_WORKER_DIR = $agentDirs.Worker
$env:TM_AGENT_STATE_DIR = $agentDirs.State

$agentArgs = @("--api-url", $effectiveApiUrl, "--start", "all")
$agentProcess = Start-TmOwnedProcess -FilePath $agentExe -ArgumentList $agentArgs -WorkingDirectory $rootDir -LogDirectory $logDir -LogName "agent" -Detach $true
Write-Host "[INFO] Host Agent started with PID $($agentProcess.Id)"

# 7. Wait for the Agent to report service snapshots, then gate on readiness rather than on
#    snapshot presence: a registered worker that is Running but never reports READY is not a
#    healthy startup, and an empty report is not a success either. Only services this run
#    asked the Agent to start count against the gate - a service the user stopped earlier
#    stays STOPPED on purpose and must not fail every launch.
Write-Host "`n[4/5] Waiting for Host Agent heartbeat and service snapshots..." -ForegroundColor Yellow
$token = $env:TM_TRADING_LOCAL_API_TOKEN
$readinessDeadline = (Get-Date).AddSeconds(120)
$snapshots = @()
$expected = @()
$ready = @()
$blocked = @()
$reportReason = "no-snapshots"
$reportStatus = 0
$agentGone = $false
$startupOk = $false

while ($true) {
    $report = Get-TmServiceSnapshots -ApiUrl $effectiveApiUrl -Token $token -ProcessId $agentProcess.Id -Attempts 1
    $reportReason = $report.Reason
    $reportStatus = $report.StatusCode
    if ($reportReason -eq "agent-exited") {
        $agentGone = $true
        break
    }
    $snapshots = @($report.Snapshots)
    $expected = @($snapshots | Where-Object {
        $_.registration_status -eq "REGISTERED" -and $_.desired_state -eq "RUNNING"
    })
    $ready = @($expected | Where-Object { $_.readiness -eq "READY" -or $_.readiness -eq "DEGRADED" })
    $blocked = @($snapshots | Where-Object { $_.retry_blocked })
    $blockedExpected = @($expected | Where-Object { $_.retry_blocked })
    $startupOk = $expected.Count -gt 0 -and $ready.Count -eq $expected.Count
    if ($startupOk) { break }
    # Do not stall silently for 120s when every non-blocked worker is already ready and
    # only retry-blocked worker(s) remain (they require an explicit operator retry action).
    if ($expected.Count -gt 0 -and $blockedExpected.Count -gt 0 -and ($ready.Count + $blockedExpected.Count) -eq $expected.Count) {
        break
    }
    if ((Get-Date) -gt $readinessDeadline) { break }
    Start-Sleep -Milliseconds 1000
}

if ($snapshots.Count -gt 0) {
    Write-Host "[INFO] Service status snapshots:"
    Show-TmServiceSnapshots -Snapshots $snapshots `
        -RecoverCommand ".\scripts\dev.ps1 -RecoverWorker <service-instance-id>"
}

if ($blocked.Count -gt 0) {
    Write-Host ("[WARN] Retry-blocked workers: {0}" -f (($blocked | ForEach-Object { $_.service_instance_id }) -join ", ")) -ForegroundColor Yellow
}

if ($agentGone) {
    Write-Host "[ERROR] Host Agent exited before it reported service state." -ForegroundColor Red
    $agentLogs = Get-TmLogPaths -Directory $logDir -Name "agent"
    Write-Host "[ERROR] Inspect Agent log at: $($agentLogs.Stderr)" -ForegroundColor Yellow
    # Nothing is left running when this launcher fails: an Agent that died on its own is
    # not a service, and an API nobody asked for would outlive the run that started it.
    Stop-TmOwnedProcess -Process $agentProcess -Label "Host Agent"
    if ($apiProcess) {
        Stop-TmOwnedProcess -Process $apiProcess -Label "Management API"
    }
    exit $ExitError
}

if (-not $startupOk) {
    if ($snapshots.Count -eq 0) {
        Write-Host ("[ERROR] The Agent reported no services (last result: {0}, HTTP {1})." -f $reportReason, $reportStatus) -ForegroundColor Red
    } else {
        Write-Host ("[ERROR] Only {0} of {1} services this launch asked for are READY/DEGRADED." -f $ready.Count, $expected.Count) -ForegroundColor Red
    }
    $agentLogs = Get-TmLogPaths -Directory $logDir -Name "agent"
    Write-Host "[INFO] Agent log: $($agentLogs.Stderr)" -ForegroundColor Gray
    if (-not $AllowDegradedStart) {
        Write-Host "[ERROR] Degraded startup is not permitted. Pass -AllowDegradedStart to start anyway." -ForegroundColor Red
        Stop-TmOwnedProcess -Process $agentProcess -Label "Host Agent"
        if ($apiProcess) {
            Stop-TmOwnedProcess -Process $apiProcess -Label "Management API"
        }
        exit $ExitError
    }
    Write-Host "[WARN] Continuing in degraded mode because -AllowDegradedStart was specified." -ForegroundColor Yellow
} else {
    Write-Host "[PASS] All $($expected.Count) requested services reported READY/DEGRADED." -ForegroundColor Green
}

# 8. Launch Desktop Control Center - only after the startup result is known.
$desktopPid = 0
if (-not $NoDesktop) {
    Write-Host "`n[5/5] Launching TM Trading Desktop Control Center..." -ForegroundColor Yellow
    $desktopExe = Join-Path $binDir "tm-trading-desktop.exe"
    # A GUI process keeps its own window: the helper's -Detach hides it and its non-detached
    # path redirects stdout/stderr to a log file, neither of which fits the Control Center.
    # PassThru still yields the PID for pids.json, and shutdown finds the process by
    # Get-TmOwnedProcesses -BinDirectory rather than by image name.
    $desktopProcess = Start-Process -FilePath $desktopExe -WorkingDirectory $rootDir -PassThru
    $desktopPid = $desktopProcess.Id
    Write-Host "[PASS] TM Trading Desktop Control Center launched (PID $desktopPid)." -ForegroundColor Green
    Write-Host "       Services are running in background. Use stop-all-services to shut down." -ForegroundColor Gray
} else {
    Write-Host "`n[5/5] Desktop launch skipped (-NoDesktop specified)." -ForegroundColor Yellow
    Write-Host "[PASS] All backend services are running in background." -ForegroundColor Green
}

# Record the PIDs this installation started, in the schema status-services reads. Only
# processes this run owns are recorded; a pre-existing API is reported, not claimed.
$pidFile = Join-Path $dataDir "pids.json"
$pidsData = [ordered]@{
    started_at = (Get-Date).ToUniversalTime().ToString("o")
    api_url = $effectiveApiUrl
    api = if ($apiProcess) { $apiProcess.Id } else { 0 }
    api_preexisting = $apiAlreadyRunning
    agent = $agentProcess.Id
    desktop = $desktopPid
    workers = @()
}
$pidsTmp = "$pidFile.tmp"
$pidsData | ConvertTo-Json | Set-Content -Path $pidsTmp -Encoding UTF8
Move-Item -Force -Path $pidsTmp -Destination $pidFile

Write-Host "==========================================================" -ForegroundColor Cyan
exit 0
