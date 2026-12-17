#Requires -Version 5.1
<#
.SYNOPSIS
    Reports status of TM Trading services for this installation.
.DESCRIPTION
    Inspects process status, API health/liveness endpoints, Host Agent lock
    and state checkpoints, and worker service snapshots.
#>

[CmdletBinding()]
param(
    [string]$EnvFile = "",
    [string]$ApiUrl = ""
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

# Locate directories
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

# Load environment
$loaded = Import-TmEnv -EnvFile $EnvFile -BaseDirectory $rootDir

# Read after the load: TM_AGENT_STATE_DIR may come from .env.
$agentDirs = Get-TmAgentDirectories -WorkerDirectory "" -StateDirectory "" `
    -DefaultWorkerDirectory $binDir -DefaultStateDirectory (Join-Path $dataDir "agent")
$stateDir = $agentDirs.State
Set-TmDefault "TM_TRADING_API_URL" "http://127.0.0.1:8787"
if ($ApiUrl -ne "") {
    $env:TM_TRADING_API_URL = $ApiUrl
}
$effectiveApiUrl = $env:TM_TRADING_API_URL

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  TM Trading Service Status (Installation: $binDir)" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Inspect running processes owned by this installation
$owned = Get-TmOwnedProcesses -BinDirectory $binDir

# Wrap in @(): a single CimInstance has no Count property in Windows PowerShell 5.1.
$apiProcs     = @($owned | Where-Object { $_.Name -like "*management-api*" })
$agentProcs   = @($owned | Where-Object { $_.Name -like "*agent*" })
$workerProcs  = @($owned | Where-Object { $_.Name -like "*worker*" })
$desktopProcs = @($owned | Where-Object { $_.Name -like "*desktop*" })

Write-Host "`n--- [Process Summary] ---" -ForegroundColor Yellow
$procTable = @(
    [pscustomobject]@{
        Component = "Management API"
        Status    = if ($apiProcs.Count -gt 0) { "RUNNING" } else { "STOPPED" }
        PID       = if ($apiProcs.Count -gt 0) { ($apiProcs.ProcessId -join ", ") } else { "-" }
    },
    [pscustomobject]@{
        Component = "Host Agent"
        Status    = if ($agentProcs.Count -gt 0) { "RUNNING" } else { "STOPPED" }
        PID       = if ($agentProcs.Count -gt 0) { ($agentProcs.ProcessId -join ", ") } else { "-" }
    },
    [pscustomobject]@{
        Component = "Worker Fleet"
        Status    = if ($workerProcs.Count -gt 0) { "$($workerProcs.Count) active" } else { "STOPPED" }
        PID       = if ($workerProcs.Count -gt 0) { ($workerProcs.ProcessId -join ", ") } else { "-" }
    },
    [pscustomobject]@{
        Component = "Desktop UI"
        Status    = if ($desktopProcs.Count -gt 0) { "RUNNING" } else { "STOPPED" }
        PID       = if ($desktopProcs.Count -gt 0) { ($desktopProcs.ProcessId -join ", ") } else { "-" }
    }
)
$procTable | Format-Table -AutoSize | Out-String | Write-Host

# 2. Inspect Management API HTTP Endpoints
Write-Host "--- [Management API Endpoints] ---" -ForegroundColor Yellow
Write-Host "  Target URL: $effectiveApiUrl"

$liveness = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health/liveness"
if ($liveness.Ok -and $liveness.StatusCode -eq 200) {
    Write-Host "  Liveness:  [PASS] HTTP 200 (Process responsive)" -ForegroundColor Green
} else {
    Write-Host "  Liveness:  [FAIL] Unreachable or returned HTTP $($liveness.StatusCode)" -ForegroundColor Red
}

$health = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health"
if ($health.Ok -and $health.StatusCode -eq 200) {
    Write-Host "  Readiness: [PASS] HTTP 200 (Storage healthy)" -ForegroundColor Green
} elseif ($health.Ok) {
    Write-Host "  Readiness: [WARN] HTTP $($health.StatusCode) (Storage not ready)" -ForegroundColor Yellow
} else {
    Write-Host "  Readiness: [FAIL] Unreachable" -ForegroundColor Red
}

# 3. Inspect Host Agent Checkpoint & Lock
Write-Host "`n--- [Host Agent State] ---" -ForegroundColor Yellow
$lockPath = Join-Path $stateDir "agent.lock"
$statePath = Join-Path $stateDir "agent-state.json"

if (Test-Path $lockPath) {
    Write-Host "  Lock File:       [ACTIVE] $lockPath" -ForegroundColor Green
} else {
    Write-Host "  Lock File:       [NONE] No active agent.lock" -ForegroundColor Gray
}

if (Test-Path $statePath) {
    $item = Get-Item $statePath
    Write-Host "  State File:      [FOUND] $statePath (Updated: $($item.LastWriteTimeUtc.ToString('o')) UTC)" -ForegroundColor Green
    try {
        $raw = Get-Content $statePath -Raw -Encoding UTF8 | ConvertFrom-Json
        Write-Host "  Schema Version:  $($raw.schemaVersion)"
        Write-Host "  Agent ID:        $($raw.agentId)"
        if ($raw.services) {
            Write-Host "  Cached Services: $($raw.services.Count) defined in checkpoint"
        }
    } catch {
        Write-Host "  State Parse:     [WARN] Could not parse agent-state.json as JSON" -ForegroundColor Yellow
    }
} else {
    Write-Host "  State File:      [NONE] No agent-state.json found in $stateDir" -ForegroundColor Gray
}

# 4. Query live service snapshots from API
$token = $env:TM_TRADING_LOCAL_API_TOKEN
if ($token -and $liveness.Ok) {
    Write-Host "`n--- [Live Service Snapshots] ---" -ForegroundColor Yellow
    $snapResult = Get-TmServiceSnapshots -ApiUrl $effectiveApiUrl -Token $token -Attempts 1
    if ($snapResult.Snapshots.Count -gt 0) {
        Show-TmServiceSnapshots -Snapshots $snapResult.Snapshots -RecoverCommand ".\scripts\dev.ps1 -RecoverWorker <service-instance-id>"
    } else {
        Write-Host "  [INFO] No active service snapshots returned by API ($($snapResult.Reason))." -ForegroundColor Gray
    }
} elseif (-not $token) {
    Write-Host "`n--- [Live Service Snapshots] ---" -ForegroundColor Yellow
    Write-Host "  [INFO] TM_TRADING_LOCAL_API_TOKEN is not set; skipping authenticated /api/v1/services query." -ForegroundColor Gray
}

Write-Host "==========================================================" -ForegroundColor Cyan
exit 0
