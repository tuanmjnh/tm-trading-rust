#Requires -Version 5.1
<#
.SYNOPSIS
    Stops TM Trading services in graceful, deterministic shutdown order.
.DESCRIPTION
    Stops processes owned by this installation in the order mandated by section 3.5:
      1. Stop Desktop Control Center (unless -KeepDesktop is specified).
      2. Signal Host Agent to initiate graceful shutdown and drain workers via IPC.
      3. Confirm workers and Host Agent have exited cleanly.
      4. Stop Management API.
    Never uses global taskkill /F /IM against image names; scopes shutdown strictly
    to process IDs running from this installation's binary directory.
#>

[CmdletBinding()]
param(
    [switch]$KeepDesktop = $false,
    [switch]$Force = $false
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

# Load configuration so the stop path can authenticate to the local shutdown channels.
$null = Import-TmEnv -BaseDirectory $rootDir -Quiet

# Locate binary directory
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
$pidFile = Join-Path $dataDir "pids.json"
$agentDirs = Get-TmAgentDirectories -WorkerDirectory "" -StateDirectory "" `
    -DefaultWorkerDirectory $binDir -DefaultStateDirectory (Join-Path $dataDir "agent")
$agentControlPath = Join-Path $agentDirs.State "agent-control.json"
$localApiToken = Get-TmEnvValue -Name "TM_TRADING_LOCAL_API_TOKEN" -Default ""
$apiUrl = (Get-TmEnvValue -Name "TM_TRADING_API_URL" -Default "http://127.0.0.1:8787").TrimEnd('/')
if (Test-Path -LiteralPath $pidFile) {
    try {
        $recorded = Get-Content -LiteralPath $pidFile -Raw | ConvertFrom-Json
        if (-not [string]::IsNullOrWhiteSpace([string]$recorded.api_url)) {
            $apiUrl = ([string]$recorded.api_url).TrimEnd('/')
        }
    } catch {
        Write-Host "[WARN] Could not read $pidFile; using TM_TRADING_API_URL." -ForegroundColor Yellow
    }
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  Stopping TM Trading Services (Installation: $binDir)" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Collect owned processes running from this installation's bin directory
$owned = Get-TmOwnedProcesses -BinDirectory $binDir
if ($owned.Count -eq 0) {
    Write-Host "[INFO] No running TM Trading processes found from $binDir." -ForegroundColor Green
    if (Test-Path $pidFile) {
        Remove-Item -Force $pidFile -ErrorAction SilentlyContinue
    }
    exit 0
}

Write-Host "[INFO] Discovered $($owned.Count) process(es) belonging to this installation:"
foreach ($proc in $owned) {
    Write-Host "  - PID $($proc.ProcessId): $($proc.Name)" -ForegroundColor Gray
}

# Segregate into roles. Wrap every filter in @() because a single CimInstance has no
# Count property in Windows PowerShell 5.1, so an unwrapped single match would look empty.
$desktopProcs = @($owned | Where-Object { $_.Name -like "*desktop*" })
$agentProcs   = @($owned | Where-Object { $_.Name -like "*agent*" })
$workerProcs  = @($owned | Where-Object { $_.Name -like "*worker*" })
$apiProcs     = @($owned | Where-Object { $_.Name -like "*management-api*" })
$otherProcs   = @($owned | Where-Object {
    $_.Name -notlike "*desktop*" -and
    $_.Name -notlike "*agent*" -and
    $_.Name -notlike "*worker*" -and
    $_.Name -notlike "*management-api*"
})

# 1. Stop Desktop if running and requested
if (-not $KeepDesktop -and $desktopProcs.Count -gt 0) {
    Write-Host "`n[1/4] Stopping Desktop Control Center..." -ForegroundColor Yellow
    foreach ($dp in $desktopProcs) {
        Write-Host "  Stopping Desktop PID $($dp.ProcessId)..."
        Stop-TmOwnedProcess -ProcessId $dp.ProcessId -Label "Desktop"
    }
} elseif ($desktopProcs.Count -gt 0) {
    Write-Host "`n[1/4] Keeping Desktop Control Center running (-KeepDesktop specified)." -ForegroundColor Gray
} else {
    Write-Host "`n[1/4] Desktop Control Center is not running." -ForegroundColor Gray
}

# 2. Stop Host Agent (triggers worker IPC drain through its loopback control channel)
if ($agentProcs.Count -gt 0) {
    Write-Host "`n[2/4] Signaling Host Agent to stop and drain workers..." -ForegroundColor Yellow
    $agentControl = $null
    if (Test-Path -LiteralPath $agentControlPath) {
        try {
            $agentControl = Get-Content -LiteralPath $agentControlPath -Raw | ConvertFrom-Json
        } catch {
            Write-Host "  [WARN] Agent control file is unreadable; using the process close request." -ForegroundColor Yellow
        }
    }
    foreach ($ap in $agentProcs) {
        Write-Host "  Stopping Host Agent PID $($ap.ProcessId)..."
        $shutdownUrl = ""
        $shutdownToken = ""
        if ($null -ne $agentControl -and [int]$agentControl.pid -eq [int]$ap.ProcessId) {
            $shutdownUrl = ([string]$agentControl.url).TrimEnd('/') + "/shutdown"
            $shutdownToken = [string]$agentControl.token
        } else {
            Write-Host "  [WARN] Agent control endpoint was not found for PID $($ap.ProcessId); using the process close request." -ForegroundColor Yellow
        }
        Stop-TmOwnedProcess -ProcessId $ap.ProcessId -Label "Host Agent" `
            -ShutdownUrl $shutdownUrl -ShutdownToken $shutdownToken -GracefulTimeoutSeconds 30
    }
} else {
    Write-Host "`n[2/4] Host Agent is not running." -ForegroundColor Gray
}

# 3. Confirm worker processes exit
Write-Host "`n[3/4] Checking worker processes..." -ForegroundColor Yellow
$workersDrained = $false
for ($i = 0; $i -lt 10; $i++) {
    $currentWorkers = @(Get-TmOwnedProcesses -BinDirectory $binDir | Where-Object { $_.Name -like "*worker*" })
    if ($currentWorkers.Count -eq 0) {
        $workersDrained = $true
        break
    }
    Start-Sleep -Milliseconds 500
}

if ($workersDrained) {
    Write-Host "  [PASS] All worker processes exited cleanly." -ForegroundColor Green
} else {
    $lingering = @(Get-TmOwnedProcesses -BinDirectory $binDir | Where-Object { $_.Name -like "*worker*" })
    Write-Host "  [WARN] $($lingering.Count) worker(s) did not exit within drain window; terminating..." -ForegroundColor Yellow
    foreach ($wp in $lingering) {
        Stop-TmOwnedProcess -ProcessId $wp.ProcessId -Label "Worker $($wp.Name)"
    }
}

# Stop any other non-API owned processes
foreach ($op in $otherProcs) {
    Stop-TmOwnedProcess -ProcessId $op.ProcessId -Label $op.Name
}

# 4. Stop Management API through its authenticated loopback shutdown endpoint
if ($apiProcs.Count -gt 0) {
    Write-Host "`n[4/4] Stopping Management API..." -ForegroundColor Yellow
    $apiShutdownUrl = ""
    if ([string]::IsNullOrWhiteSpace($localApiToken)) {
        Write-Host "  [WARN] TM_TRADING_LOCAL_API_TOKEN is not set; using the process close request." -ForegroundColor Yellow
    } else {
        $apiShutdownUrl = "$apiUrl/api/v1/system/shutdown"
    }
    foreach ($ap in $apiProcs) {
        Write-Host "  Stopping Management API PID $($ap.ProcessId)..."
        Stop-TmOwnedProcess -ProcessId $ap.ProcessId -Label "Management API" `
            -ShutdownUrl $apiShutdownUrl -ShutdownToken $localApiToken -GracefulTimeoutSeconds 15
    }
} else {
    Write-Host "`n[4/4] Management API is not running." -ForegroundColor Gray
}

# Clean up PID file
if (Test-Path $pidFile) {
    Remove-Item -Force $pidFile -ErrorAction SilentlyContinue
}

# Final check
$remaining = Get-TmOwnedProcesses -BinDirectory $binDir
if ($remaining.Count -eq 0) {
    Write-Host "`n[PASS] All TM Trading services have stopped." -ForegroundColor Green
} else {
    Write-Host "`n[WARN] $($remaining.Count) process(es) still active:" -ForegroundColor Yellow
    foreach ($rp in $remaining) {
        Write-Host "  - PID $($rp.ProcessId): $($rp.Name)" -ForegroundColor Yellow
    }
}

Write-Host "==========================================================" -ForegroundColor Cyan
exit 0
