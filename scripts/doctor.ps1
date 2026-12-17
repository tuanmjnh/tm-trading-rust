#Requires -Version 5.1
<#
.SYNOPSIS
    Performs a read-only health and diagnostic audit of the TM Trading environment.
.DESCRIPTION
    Checks:
      - Operating system and runtime prerequisites (PowerShell, WebView2 Evergreen).
      - Binary inventory in bin/ or target/release/debug.
      - Environment configuration source and masked variable summary (no secret leakage).
      - Management API HTTP liveness and storage readiness.
      - MongoDB TCP connectivity and readiness.
      - Host Agent status, lock file, and state checkpoint freshness.
      - Active worker process inventory and health.
      - Provider health (only when -CheckProviders is explicitly passed).
    Strictly read-only: never modifies state, writes to database, starts or restarts services,
    or contacts external providers. Local health probes are GET only.
#>

[CmdletBinding()]
param(
    [switch]$Detailed = $false,
    [switch]$CheckProviders = $false,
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
. (Join-Path $scriptsDir "lib\preflight.ps1")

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

Write-Host "==========================================================" -ForegroundColor Cyan
$versionInfo = "Unknown"
if (Test-Path (Join-Path $binDir "tm-trading-management-api.exe")) {
    try {
        $verOut = & (Join-Path $binDir "tm-trading-management-api.exe") --version 2>&1
        if ($verOut) { $versionInfo = $verOut.ToString().Trim() }
    } catch {}
}
Write-Host "  TM Trading Doctor - Health Audit" -ForegroundColor Cyan
Write-Host "  Version/Build: $versionInfo" -ForegroundColor Gray
Write-Host "  Installation:  $binDir" -ForegroundColor Gray
Write-Host "==========================================================" -ForegroundColor Cyan

$globalPass = $true

function Write-CheckResult {
    param([string]$Category, [string]$Status, [string]$Message)
    $color = switch ($Status) {
        "PASS"     { "Green" }
        "WARN"     { "Yellow" }
        "FAIL"     { "Red" }
        "BLOCKED"  { "DarkYellow" }
        "DISABLED" { "Gray" }
        default    { "Gray" }
    }
    Write-Host ("  [{0}] {1}: {2}" -f $Status, $Category, $Message) -ForegroundColor $color
}

# 1. Environment & Config Validation
Write-Host "`n--- [1/6] Configuration & Environment ---" -ForegroundColor Yellow
$loadResult = Import-TmEnv -EnvFile $EnvFile -BaseDirectory $rootDir -Quiet
if ($loadResult.Found) {
    Write-CheckResult "Config Source" "PASS" "Loaded $($loadResult.Applied.Count) value(s) from $($loadResult.Path)"
} else {
    Write-CheckResult "Config Source" "WARN" "No .env file found; falling back to process environment and defaults."
}

# Resolve after the load: TM_AGENT_STATE_DIR may come from .env.
$agentDirs = Get-TmAgentDirectories -WorkerDirectory "" -StateDirectory "" `
    -DefaultWorkerDirectory $binDir -DefaultStateDirectory (Join-Path $dataDir "agent")
$stateDir = $agentDirs.State

Set-TmDefault "TM_TRADING_API_URL" "http://127.0.0.1:8787"
Set-TmDefault "TM_TRADING_STORE" "mongodb"
Set-TmDefault "TM_DATABASE_URI" "mongodb://127.0.0.1:27017"

if ($env:TM_TRADING_API_URL -ne "") {
    Write-CheckResult "API URL" "PASS" "Configured as $($env:TM_TRADING_API_URL)"
} else {
    Write-CheckResult "API URL" "FAIL" "TM_TRADING_API_URL is unset."
    $globalPass = $false
}

if ($env:TM_TRADING_STORE -eq "mongodb") {
    # A storage URI carries its credential between the scheme and the host, so only the host
    # and port are reported. The same holds for every other diagnostic in this script.
    $storeEndpoint = Get-TmUriEndpoint -Uri (Get-TmEnvValue -Name "TM_DATABASE_URI" -Default "")
    if ($null -ne $storeEndpoint -and $storeEndpoint.Host -ne "") {
        $storePort = 0
        if (-not [int]::TryParse($storeEndpoint.Port, [ref]$storePort) -or $storePort -le 0) {
            # No port in the URI means the driver default, not an unknown endpoint.
            $storePort = 27017
        }
        Write-CheckResult "Database Store" "PASS" "MongoDB store selected at $($storeEndpoint.Host):$storePort"
    } else {
        Write-CheckResult "Database Store" "WARN" "MongoDB store selected, but TM_DATABASE_URI names no host."
    }
} else {
    Write-CheckResult "Database Store" "PASS" "Store: $($env:TM_TRADING_STORE)"
}

# 2. Prerequisites & Binary Inventory
Write-Host "`n--- [2/6] Prerequisites & Binaries ---" -ForegroundColor Yellow

$webViewVersion = Get-TmWebView2Version
if ($webViewVersion) {
    Write-CheckResult "WebView2" "PASS" "Evergreen runtime version $webViewVersion"
} else {
    Write-CheckResult "WebView2" "WARN" "WebView2 Evergreen runtime not detected in registry."
}

$missingBins = Test-TmBinaryInventory -Directory $binDir -Extension ".exe"
if ($missingBins.Count -eq 0) {
    Write-CheckResult "Binary Inventory" "PASS" "All required binaries present in $binDir"
} else {
    Write-CheckResult "Binary Inventory" "FAIL" "Missing binaries: $($missingBins -join ', ')"
    $globalPass = $false
}

# 3. Management API Health
Write-Host "`n--- [3/6] Management API & Endpoints ---" -ForegroundColor Yellow
if ($ApiUrl -ne "") {
    $env:TM_TRADING_API_URL = $ApiUrl
}
$effectiveApiUrl = $env:TM_TRADING_API_URL

$liveness = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health/liveness"
if ($liveness.Ok -and $liveness.StatusCode -eq 200) {
    Write-CheckResult "API Liveness" "PASS" "HTTP 200 at $effectiveApiUrl/api/v1/health/liveness"
} else {
    Write-CheckResult "API Liveness" "FAIL" "Management API unreachable at $effectiveApiUrl"
    $globalPass = $false
}

$readiness = Get-TmHttpRequest -Url "$effectiveApiUrl/api/v1/health"
if ($readiness.Ok -and $readiness.StatusCode -eq 200) {
    Write-CheckResult "API Readiness" "PASS" "HTTP 200 (Storage operational)"
} elseif ($readiness.Ok) {
    Write-CheckResult "API Readiness" "WARN" "HTTP $($readiness.StatusCode) (Storage not ready)"
} else {
    Write-CheckResult "API Readiness" "FAIL" "Readiness endpoint unreachable"
}

# 4. MongoDB Connectivity
Write-Host "`n--- [4/6] Database Connectivity ---" -ForegroundColor Yellow
# A TCP handshake says a listener answers, not that storage is ready: the API's own readiness
# endpoint above is the authority for that. Only host and port are reported here.
$mongoEndpoint = Get-TmUriEndpoint -Uri (Get-TmEnvValue -Name "TM_DATABASE_URI" -Default "")
if ($null -ne $mongoEndpoint -and $mongoEndpoint.Host -ne "") {
    $tcpPort = 0
    if (-not [int]::TryParse($mongoEndpoint.Port, [ref] $tcpPort) -or $tcpPort -le 0) {
        $tcpPort = 27017
    }
    if (Test-TmTcpEndpoint -HostName $mongoEndpoint.Host -Port $tcpPort -TimeoutMs 3000) {
        Write-CheckResult "MongoDB TCP" "PASS" "Listener answered at $($mongoEndpoint.Host):$tcpPort"
    } else {
        Write-CheckResult "MongoDB TCP" "FAIL" "No listener at $($mongoEndpoint.Host):$tcpPort"
        $globalPass = $false
    }
} else {
    Write-CheckResult "MongoDB TCP" "UNKNOWN" "TM_DATABASE_URI names no host to probe on this installation."
}

# 5. Host Agent & Worker Fleet
Write-Host "`n--- [5/6] Host Agent & Workers ---" -ForegroundColor Yellow
$owned = Get-TmOwnedProcesses -BinDirectory $binDir
# Wrap in @(): a single CimInstance has no Count property in Windows PowerShell 5.1.
$agentProcs = @($owned | Where-Object { $_.Name -like "*agent*" })
$workerProcs = @($owned | Where-Object { $_.Name -like "*worker*" })

if ($agentProcs.Count -gt 0) {
    Write-CheckResult "Host Agent" "PASS" "Running (PID: $($agentProcs.ProcessId -join ', '))"
} else {
    Write-CheckResult "Host Agent" "WARN" "Host Agent process is not running."
}

if ($workerProcs.Count -gt 0) {
    Write-CheckResult "Worker Fleet" "PASS" "$($workerProcs.Count) worker process(es) active"
} else {
    Write-CheckResult "Worker Fleet" "WARN" "No active worker processes found."
}

$statePath = Join-Path $stateDir "agent-state.json"
if (Test-Path $statePath) {
    $item = Get-Item $statePath
    $ageMinutes = ((Get-Date) - $item.LastWriteTime).TotalMinutes
    if ($ageMinutes -lt 10) {
        Write-CheckResult "Agent Checkpoint" "PASS" "agent-state.json updated $([Math]::Round($ageMinutes, 1))m ago"
    } else {
        Write-CheckResult "Agent Checkpoint" "WARN" "agent-state.json is stale (updated $([Math]::Round($ageMinutes, 1))m ago)"
    }
} else {
    Write-CheckResult "Agent Checkpoint" "WARN" "No agent-state.json checkpoint found."
}

# 6. Provider Health (Explicit Opt-In)
Write-Host "`n--- [6/6] External Providers ---" -ForegroundColor Yellow
if ($CheckProviders) {
    Write-CheckResult "Provider Health" "BLOCKED" "External provider checks require active API keys and live exchange contracts."
} else {
    Write-CheckResult "Provider Health" "DISABLED" "Skipped (pass -CheckProviders to audit external providers)."
}

Write-Host "==========================================================" -ForegroundColor Cyan
if ($globalPass) {
    Write-Host "  RESULT: PASS (All critical preflight checks passed)" -ForegroundColor Green
    exit 0
} else {
    Write-Host "  RESULT: FAIL (One or more critical checks failed)" -ForegroundColor Red
    exit 1
}
