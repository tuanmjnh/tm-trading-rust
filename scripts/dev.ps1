<#
.SYNOPSIS
    Starts the local development stack: management API, Host Agent, and Desktop.

.DESCRIPTION
    Configuration comes from the process environment first, then the repository
    .env file parsed by scripts/lib/load-env.ps1. A parameter overrides a value
    only when it is passed explicitly. Secrets are never hard-coded here and are
    never printed.

    Startup order: load and validate configuration, build and verify binaries,
    start the API, wait for GET /api/v1/health, start the Host Agent, wait for
    service snapshots, then start the Desktop. Cleanup stops only the processes
    this run started, identified by their process IDs.

.PARAMETER EnvFile
    Explicit .env path. When omitted the loader walks upward from this directory.

.PARAMETER ApiUrl
    Management API origin, for example http://127.0.0.1:8787. Overrides
    TM_TRADING_API_URL only when passed.

.PARAMETER Locale
    UI locale ('en' or 'vi'). Overrides TM_TRADING_LOCALE only when passed.

.PARAMETER WorkerDir
    Directory the Host Agent reads worker executables from. Overrides
    TM_WORKER_DIR only when passed.

.PARAMETER StateDir
    Directory the Host Agent writes its checkpoint to. Overrides
    TM_AGENT_STATE_DIR only when passed. Never deleted by this script.

.PARAMETER Watch
    Rebuild and restart the Desktop when its sources change.

.PARAMETER Clean
    Run cargo clean before building.

.PARAMETER SkipBuild
    Use the binaries already in target\debug instead of building them.

.PARAMETER AllowDegradedStart
    Start the Desktop even when the API or Agent startup result is not healthy.

.PARAMETER RecoverWorker
    Post a scoped restart operation for one service instance and exit. Requires
    the API to be running already.

.PARAMETER WithBackend
    Set to $false to skip the API and Host Agent and start only the Desktop.

.EXAMPLE
    .\scripts\dev.ps1

.EXAMPLE
    .\scripts\dev.ps1 -Watch -Locale en

.EXAMPLE
    .\scripts\dev.ps1 -EnvFile ..\.env.local -SkipBuild

.EXAMPLE
    .\scripts\dev.ps1 -RecoverWorker market-worker
#>
[CmdletBinding()]
param(
    [string]$EnvFile = "",
    [string]$ApiUrl = "",
    [string]$Locale = "",
    [string]$WorkerDir = "",
    [string]$StateDir = "",
    [string]$RecoverWorker = "",
    [switch]$WithBackend = $true,
    [switch]$Watch = $false,
    [switch]$Clean = $false,
    [switch]$SkipBuild = $false,
    [switch]$AllowDegradedStart = $false
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

. (Join-Path $PSScriptRoot "lib\load-env.ps1")
. (Join-Path $PSScriptRoot "lib\runtime.ps1")

$ExitError = $script:TmRuntimeExitError

# Local Windows builds need writable TMP/TEMP outside OneDrive paths; cl.exe
# fails with error D8050 otherwise.
$defaultTemp = [System.IO.Path]::GetTempPath().TrimEnd('\')
foreach ($variable in @("TMP", "TEMP")) {
    $current = [Environment]::GetEnvironmentVariable($variable)
    if ([string]::IsNullOrWhiteSpace($current) -or -not (Test-Path -LiteralPath $current)) {
        if ($defaultTemp -and (Test-Path -LiteralPath $defaultTemp)) {
            [Environment]::SetEnvironmentVariable($variable, $defaultTemp)
        } else {
            $localTemp = Join-Path $RepoRoot "target\tmp"
            New-Item -ItemType Directory -Path $localTemp -Force | Out-Null
            [Environment]::SetEnvironmentVariable($variable, $localTemp)
        }
    }
}

$loaded = Import-TmEnv -EnvFile $EnvFile
if (-not $loaded.Found) {
    Write-Host "[INFO] No .env file found. Using the process environment and crate defaults."
}

if ($Locale -ne "") {
    switch ($Locale.ToLowerInvariant()) {
        { $_ -in "en", "en-us" } { $env:TM_TRADING_LOCALE = "en" }
        { $_ -in "vi", "vi-vn" } { $env:TM_TRADING_LOCALE = "vi" }
        default {
            Write-Host "[ERROR] -Locale must be 'en' or 'vi'. Got '$Locale'."
            exit $script:TmEnvExitConfiguration
        }
    }
}

Set-TmDefault "TM_TRADING_LOCALE" "vi"
Set-TmDefault "TM_LOG_FORMAT" "compact"
Set-TmDefault "RUST_LOG" "info,tm_trading_desktop=info"
Set-TmDefault "TM_TRADING_STORE" "mongodb"

# Developer conveniences, not deployment defaults: applied only when .env and the
# process environment both left the name unset. Source-of-truth flags, symbol
# lists, owner scope and database settings come from .env so one policy applies
# to the API, the Agent, and every worker.
if ($WithBackend) {
    Set-TmDefault "TM_STORAGE_ALLOW_INSECURE_DEV" "1"
    Set-TmDefault "TM_TRADING_MARKET_WORKER_ENABLED" "1"
    Set-TmDefault "TM_TRADING_RESEARCH_WORKER_ENABLED" "1"
    Set-TmDefault "TM_TRADING_NEWS_WORKER_ENABLED" "1"
    Set-TmDefault "TM_TRADING_AI_WORKER_ENABLED" "1"
    Set-TmDefault "TM_TRADING_NOTIFICATION_WORKER_ENABLED" "1"
}

if ($ApiUrl -ne "") {
    $env:TM_TRADING_API_URL = $ApiUrl
}
$ApiUrl = (Get-TmEnvValue -Name "TM_TRADING_API_URL" -Default "http://127.0.0.1:8787").TrimEnd('/')

if ($RecoverWorker -ne "") {
    $recoverToken = Get-TmEnvValue -Name "TM_TRADING_LOCAL_API_TOKEN"
    if (-not $recoverToken) {
        Write-Host "[ERROR] TM_TRADING_LOCAL_API_TOKEN is not set. Define it in .env to recover a worker."
        exit $script:TmEnvExitConfiguration
    }
    $headers = @{
        Authorization = "Bearer $recoverToken"
        "Idempotency-Key" = [guid]::NewGuid().ToString()
    }
    $body = @{ service_instance_id = $RecoverWorker; action = "restart" } | ConvertTo-Json
    $created = Get-TmHttpRequest `
        -Url "$ApiUrl/api/v1/services/$RecoverWorker/operations" `
        -Method "Post" -Headers $headers -Body $body
    if (-not $created.Ok) {
        Write-Host "[ERROR] Restart request for $RecoverWorker failed (HTTP $($created.StatusCode)). $($created.Body)"
        Write-Host "[INFO] The API must already be running. Start it with .\scripts\dev.ps1 first."
        exit $ExitError
    }
    $operation = $created.Body | ConvertFrom-Json
    Write-Host "[OK] Restart operation $($operation.operation_id) accepted for $RecoverWorker."
    for ($attempt = 0; $attempt -lt 30; $attempt++) {
        $status = Get-TmHttpRequest -Url "$ApiUrl/api/v1/operations/$($operation.operation_id)" -Headers $headers
        if ($status.Ok) {
            $current = $status.Body | ConvertFrom-Json
            Write-Host ("[INFO] status={0} attempt={1} summary={2} error={3}" -f `
                $current.status, $current.attempt, $current.result_summary, $current.redacted_error)
            switch ($current.status) {
                "succeeded" { exit 0 }
                { $_ -in "failed", "cancelled", "expired" } { exit $ExitError }
            }
        }
        Start-Sleep -Milliseconds 1000
    }
    Write-Host "[WARN] Operation $($operation.operation_id) did not reach a terminal status in time."
    exit $ExitError
}

$requiredNames = @("TM_TRADING_LOCAL_API_TOKEN")
if ($WithBackend) {
    $requiredNames += "TM_TRADING_AGENT_TOKEN"
}
$missing = Test-TmEnvMissing -Names $requiredNames
if ($missing.Count -gt 0) {
    foreach ($name in $missing) {
        Write-Host "[ERROR] $name is not set. Define it in .env for the local development stack."
    }
    Write-Host "[INFO] Copy .env.example and fill in the values. This script never prints a secret."
    exit $script:TmEnvExitConfiguration
}

if ($WithBackend) {
    $store = Get-TmEnvValue -Name "TM_TRADING_STORE" -Default "mongodb"
    if ($store -ne "mongodb") {
        Write-Host "[ERROR] TM_TRADING_STORE is '$store'. This development flow requires 'mongodb' and never falls back to memory."
        Write-Host "[INFO] Set TM_TRADING_STORE=mongodb in .env."
        exit $script:TmEnvExitConfiguration
    }
    if (-not (Get-TmEnvValue -Name "TM_DATABASE_URI")) {
        Write-Host "[INFO] TM_DATABASE_URI is not set; the API will use its crate default."
    }
}

if ($Clean) {
    Write-Host "[INFO] Running cargo clean"
    & cargo clean
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] cargo clean failed."
        exit $ExitError
    }
}

if ($SkipBuild) {
    Write-Host "[INFO] Skipping build (-SkipBuild)."
} else {
    Write-Host "[INFO] Building workspace binaries"
    & cargo build --workspace --bins
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] cargo build --workspace --bins failed."
        exit $ExitError
    }
}

$debugDir = Join-Path $RepoRoot "target\debug"
$missingBinaries = Test-TmBinaryInventory -Directory $debugDir -Extension ".exe"
if ($missingBinaries.Count -gt 0) {
    Write-Host "[ERROR] Expected executables are missing from target\debug: $($missingBinaries -join ', ')"
    Write-Host "[INFO] Remove -SkipBuild or run: cargo build --workspace --bins"
    exit $ExitError
}

$logDirectory = Initialize-TmLogDirectory (Join-Path $RepoRoot "target\logs")
$desktopRoot = Join-Path $RepoRoot "apps\desktop"

$apiExe = Join-Path $debugDir "tm-trading-management-api.exe"
$agentExe = Join-Path $debugDir "tm-trading-agent.exe"
$desktopExe = Join-Path $debugDir "tm-trading-desktop.exe"

$apiProcess = $null
$agentProcess = $null
$desktopProcess = $null
$apiAlreadyRunning = $false

# The Agent and the API are hidden-console processes, so a window-close request never
# reaches them. Both expose a loopback shutdown endpoint; graceful shutdown asks that
# endpoint first, and Stop-TmOwnedProcess forces only when the wait expires.
function Get-TmAgentShutdownParameters {
    param([int]$ProcessId)
    $result = @{ ShutdownUrl = ""; ShutdownToken = "" }
    $stateDirectory = $env:TM_AGENT_STATE_DIR
    if ([string]::IsNullOrWhiteSpace($stateDirectory)) { return $result }
    $controlPath = Join-Path $stateDirectory "agent-control.json"
    if (-not (Test-Path -LiteralPath $controlPath)) { return $result }
    try {
        $control = Get-Content -LiteralPath $controlPath -Raw | ConvertFrom-Json
    } catch {
        Write-Host "[WARN] The Agent control file is unreadable; using the process close request."
        return $result
    }
    if ([int]$control.pid -ne $ProcessId) { return $result }
    $result.ShutdownUrl = ([string]$control.url).TrimEnd('/') + "/shutdown"
    $result.ShutdownToken = [string]$control.token
    return $result
}

function Stop-TmDevAgent {
    param($Process)
    if (-not $Process) { return }
    $parameters = Get-TmAgentShutdownParameters -ProcessId ([int]$Process.Id)
    Stop-TmOwnedProcess -Process $Process -Label "Host Agent" `
        -ShutdownUrl $parameters.ShutdownUrl -ShutdownToken $parameters.ShutdownToken `
        -GracefulTimeoutSeconds 30
}

function Stop-TmDevApi {
    param($Process)
    if (-not $Process) { return }
    $token = Get-TmEnvValue -Name "TM_TRADING_LOCAL_API_TOKEN"
    $shutdownUrl = ""
    if (-not [string]::IsNullOrWhiteSpace($token)) {
        $shutdownUrl = "$ApiUrl/api/v1/system/shutdown"
    }
    Stop-TmOwnedProcess -Process $Process -Label "management API" `
        -ShutdownUrl $shutdownUrl -ShutdownToken $token -GracefulTimeoutSeconds 15
}

try {
    if ($WithBackend) {
        $liveness = Get-TmHttpRequest -Url "$ApiUrl/api/v1/health/liveness"
        if ($liveness.Ok) {
            $apiAlreadyRunning = $true
            Write-Host "[OK] A management API is already answering on $ApiUrl."
        } else {
            $apiLogPath = Join-Path $logDirectory "api.err.log"
            Write-Host "[INFO] Starting the management API on $ApiUrl"
            $apiProcess = Start-TmOwnedProcess -FilePath $apiExe `
                -WorkingDirectory $RepoRoot `
                -LogDirectory $logDirectory `
                -LogName "api"

            $health = Wait-TmApiHealth -ApiUrl $ApiUrl -ProcessId $apiProcess.Id
            if ($health.Reason -eq "exited") {
                Write-Host "[ERROR] The management API exited before it became ready."
                Write-Host "[INFO] Log: $apiLogPath"
                exit $ExitError
            }
            if (-not $health.Healthy) {
                Write-Host "[ERROR] The management API is not healthy on $ApiUrl/api/v1/health (HTTP $($health.StatusCode))."
                if ($health.LivenessOk) {
                    Write-Host "[ERROR] The process is alive but its storage is not ready, so this run is not a success."
                }
                if ($health.Body) {
                    Write-Host "[INFO] Response: $($health.Body)"
                }
                Stop-TmOwnedProcess -Process $apiProcess -Label "management API"
                $apiProcess = $null
                Write-Host "[INFO] Log: $apiLogPath"
                Write-Host "[INFO] Check that MongoDB is reachable and that TM_DATABASE_URI and TM_STORAGE_ALLOW_INSECURE_DEV match it."
                exit $ExitError
            }
            Write-Host "[OK] The management API is healthy (PID $($apiProcess.Id))."
        }

        $agentDirectories = Get-TmAgentDirectories `
            -WorkerDirectory $WorkerDir `
            -StateDirectory $StateDir `
            -DefaultWorkerDirectory $debugDir `
            -DefaultStateDirectory (Join-Path $debugDir "data\agent")
        $workerDirectory = $agentDirectories.Worker
        $stateDirectory = $agentDirectories.State
        if (-not (Test-Path -LiteralPath $workerDirectory)) {
            Write-Host "[ERROR] Worker directory does not exist: $workerDirectory"
            exit $ExitError
        }
        New-Item -ItemType Directory -Path $stateDirectory -Force | Out-Null
        $env:TM_WORKER_DIR = $workerDirectory
        $env:TM_AGENT_STATE_DIR = $stateDirectory
        Write-Host "[INFO] Agent worker directory: $workerDirectory"
        Write-Host "[INFO] Agent state directory: $stateDirectory (kept between runs)"

        $agentLogPath = Join-Path $logDirectory "agent.err.log"
        Write-Host "[INFO] Starting the Host Agent"
        $agentProcess = Start-TmOwnedProcess -FilePath $agentExe `
            -WorkingDirectory $RepoRoot `
            -ArgumentList @("--api-url", $ApiUrl, "--start", "all") `
            -LogDirectory $logDirectory `
            -LogName "agent"

        $reported = Get-TmServiceSnapshots `
            -ApiUrl $ApiUrl `
            -Token (Get-TmEnvValue -Name "TM_TRADING_LOCAL_API_TOKEN") `
            -ProcessId $agentProcess.Id
        $snapshots = $reported.Snapshots

        if (-not $snapshots) {
            if ($reported.Reason -eq "missing-token") {
                Write-Host "[ERROR] TM_TRADING_LOCAL_API_TOKEN is not set, so service snapshots cannot be read."
            } else {
                Write-Host "[ERROR] The Agent did not report service snapshots on $ApiUrl/api/v1/services."
            }
            Write-Host "[INFO] Agent log: $agentLogPath"
            if (-not $AllowDegradedStart) {
                Stop-TmDevAgent -Process $agentProcess
                $agentProcess = $null
                Stop-TmDevApi -Process $apiProcess
                $apiProcess = $null
                Write-Host "[INFO] Pass -AllowDegradedStart to launch the Desktop anyway."
                exit $ExitError
            }
            Write-Host "[WARN] Continuing in degraded mode because -AllowDegradedStart was passed."
        } else {
            Show-TmServiceSnapshots -Snapshots $snapshots
        }
    }

    Write-Host "[INFO] Starting the Desktop (locale '$(Get-TmEnvValue -Name 'TM_TRADING_LOCALE' -Default 'en')')"
    if ($Watch) {
        $cargoWatch = Get-Command cargo-watch -ErrorAction SilentlyContinue
        if ($cargoWatch) {
            Write-Host "[INFO] Watching with 'cargo watch -x run -p tm-trading-desktop'"
            # Started as a tracked process so cleanup can stop the watcher and the
            # Desktop it launches; a foreground call would leave them running.
            $desktopProcess = Start-TmOwnedProcess -FilePath $cargoWatch.Source `
                -WorkingDirectory $RepoRoot `
                -ArgumentList @("watch", "-x", "run -p tm-trading-desktop", "-w", "apps/desktop") `
                -LogDirectory $logDirectory `
                -LogName "desktop-watch"
            Write-Host "[INFO] Watch log: $(Join-Path $logDirectory 'desktop-watch.err.log')"
            while (Get-Process -Id $desktopProcess.Id -ErrorAction SilentlyContinue) {
                Start-Sleep -Seconds 1
            }
        } else {
            Write-Host "[INFO] cargo-watch is not installed; using the built-in file watcher."
            Write-Host "[INFO] Desktop log: $(Join-Path $logDirectory 'desktop.err.log')"
            $desktopProcess = Start-TmOwnedProcess -FilePath $desktopExe `
                -WorkingDirectory $RepoRoot `
                -LogDirectory $logDirectory `
                -LogName "desktop"
            $watcher = New-Object System.IO.FileSystemWatcher((Join-Path $desktopRoot "src"), "*.*")
            $watcher.NotifyFilter = [System.IO.NotifyFilters]::LastWrite
            $watcher.EnableRaisingEvents = $true
            try {
                while ($true) {
                    $event = $watcher.WaitForChanged([System.IO.WatcherChangeTypes]::Changed, 2000)
                    if ($event.TimedOut) {
                        if (-not (Get-Process -Id $desktopProcess.Id -ErrorAction SilentlyContinue)) {
                            Write-Host "[INFO] The Desktop exited."
                            break
                        }
                        continue
                    }
                    Write-Host "[INFO] Changed $($event.Name); rebuilding the Desktop"
                    & cargo build -p tm-trading-desktop
                    if ($LASTEXITCODE -ne 0) {
                        Write-Host "[WARN] Build failed; the running Desktop keeps its current build."
                        continue
                    }
                    Stop-TmOwnedProcess -Process $desktopProcess -Label "Desktop"
                    $desktopProcess = Start-TmOwnedProcess -FilePath $desktopExe `
                        -WorkingDirectory $RepoRoot `
                        -LogDirectory $logDirectory `
                        -LogName "desktop"
                }
            } finally {
                $watcher.Dispose()
            }
        }
    } else {
        $desktopProcess = Start-TmOwnedProcess -FilePath $desktopExe `
            -WorkingDirectory $RepoRoot `
            -LogDirectory $logDirectory `
            -LogName "desktop"
        Write-Host "[OK] Desktop started (PID $($desktopProcess.Id)). Log: $(Join-Path $logDirectory 'desktop.err.log')"
        while (Get-Process -Id $desktopProcess.Id -ErrorAction SilentlyContinue) {
            Start-Sleep -Seconds 1
        }
    }
} finally {
    Write-Host "[INFO] Shutting down this development run (PID-scoped)."
    Stop-TmOwnedProcess -Process $desktopProcess -Label "Desktop"
    if ($agentProcess) {
        # The Agent drains its workers through the worker control channel when it
        # closes on its own, so stop the Agent before the API.
        Stop-TmDevAgent -Process $agentProcess
        Write-Host ("[INFO] Worker exit state: {0}\agent-state.json or {1}" -f $env:TM_AGENT_STATE_DIR, (Join-Path $logDirectory "agent.err.log"))
    }
    if ($apiProcess) {
        Stop-TmDevApi -Process $apiProcess
    }
    if ($apiAlreadyRunning) {
        Write-Host "[INFO] Left the pre-existing management API running."
    }
    Set-Location $RepoRoot
}

exit 0
