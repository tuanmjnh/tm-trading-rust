#Requires -Version 5.1
<#
Shared runtime helpers for every TM Trading Rust launcher on Windows.

Dot-source this file after scripts\lib\load-env.ps1:

    . (Join-Path $PSScriptRoot 'lib\load-env.ps1')
    . (Join-Path $PSScriptRoot 'lib\runtime.ps1')

scripts\dev.ps1, the packaged start / stop / status launchers and scripts\doctor.ps1
all call these helpers so one implementation decides how a process is started, how
readiness is awaited, and how a process is stopped.

Two rules these helpers exist to enforce.

Liveness and readiness are different questions. A running PID is not a ready service,
so Wait-TmApiHealth reports the HTTP status of GET /api/v1/health. A port that accepts
a TCP connection is not a readiness signal and is never used as one.

Shutdown is PID-scoped and graceful first. Stop-TmOwnedProcess asks one process,
identified by PID, to close on its own so the Host Agent can drain its workers through
the worker control channel. Force termination is a logged last resort. No helper here
kills a process by image name, and no helper touches another installation's processes.

Diagnostics never carry a secret. Messages name a variable, a path, or a status code.
#>

$script:TmRuntimeExitError = 1
$script:TmLogMaxBytes = 5242880

# The worker executables the Host Agent resolves inside the worker directory, plus the
# three long-running processes. Package scripts, the dev launchers and the doctor all
# read this list so their binary inventory cannot drift.
$script:TmBinaryNames = @(
    "tm-trading-management-api",
    "tm-trading-agent",
    "tm-trading-desktop",
    "tm-trading-sample-worker",
    "tm-trading-market-worker",
    "tm-trading-research-worker",
    "tm-trading-news-worker",
    "tm-trading-ai-worker",
    "tm-trading-notification-worker"
)

# Sets a value only when the name is still unset, so a developer's shell keeps
# precedence over the launcher and the launcher keeps precedence over nothing.
function Set-TmDefault {
    param([string]$Name, [string]$Value)
    if (-not (Test-Path -LiteralPath "env:$Name")) {
        Set-Item -LiteralPath "env:$Name" -Value $Value
    }
}

function Initialize-TmLogDirectory {
    param([string]$Directory)
    New-Item -ItemType Directory -Path $Directory -Force | Out-Null
    return $Directory
}

# Returns the stdout and stderr paths for one service, rotating either file when it has
# reached the size limit. The rotated file keeps a timestamp suffix so the previous run
# stays readable.
function Get-TmLogPaths {
    param([string]$Directory, [string]$Name)
    $stdoutPath = Join-Path $Directory "$Name.log"
    $stderrPath = Join-Path $Directory "$Name.err.log"
    foreach ($candidate in @($stdoutPath, $stderrPath)) {
        if (Test-Path -LiteralPath $candidate) {
            $item = Get-Item -LiteralPath $candidate
            if ($item.Length -ge $script:TmLogMaxBytes) {
                $rotated = "$candidate.$(Get-Date -Format 'yyyyMMddHHmmss')"
                Move-Item -LiteralPath $candidate -Destination $rotated -Force
                Write-Host "[INFO] Rotated $($item.Name) to $(Split-Path -Leaf $rotated)"
            }
        }
    }
    return [pscustomobject]@{ Stdout = $stdoutPath; Stderr = $stderrPath }
}

# Performs one HTTP request and never throws. A transport failure reports
# Ok = false with StatusCode 0 so a caller can tell "no answer" from "answered badly".
function Get-TmHttpRequest {
    param(
        [string]$Url,
        [string]$Method = "Get",
        [hashtable]$Headers = @{},
        [string]$Body = ""
    )
    try {
        $params = @{
            Uri = $Url
            Method = $Method
            UseBasicParsing = $true
            TimeoutSec = 10
            Headers = $Headers
        }
        if ($Body -ne "") {
            $params["ContentType"] = "application/json"
            $params["Body"] = $Body
        }
        $response = Invoke-WebRequest @params
        return [pscustomobject]@{
            Ok = $true
            StatusCode = [int]$response.StatusCode
            Body = $response.Content
        }
    } catch {
        $statusCode = 0
        if ($_.Exception.Response) {
            $statusCode = [int]$_.Exception.Response.StatusCode
        }
        $body = ""
        if ($_.ErrorDetails.Message) {
            $body = $_.ErrorDetails.Message
        }
        return [pscustomobject]@{ Ok = $false; StatusCode = $statusCode; Body = $body }
    }
}

# Starts one owned process with its output captured into the log directory. Returns the
# process object so the caller can stop it by PID.
function Start-TmOwnedProcess {
    param(
        [string]$FilePath,
        [string[]]$ArgumentList = @(),
        [string]$WorkingDirectory,
        [string]$LogDirectory,
        [string]$LogName,
        [switch]$Detach = $false
    )
    $logs = Get-TmLogPaths -Directory $LogDirectory -Name $LogName
    $params = @{
        FilePath = $FilePath
        PassThru = $true
        RedirectStandardOutput = $logs.Stdout
        RedirectStandardError = $logs.Stderr
    }
    if ($WorkingDirectory) {
        $params["WorkingDirectory"] = $WorkingDirectory
    }
    if ($Detach) {
        $params["WindowStyle"] = "Hidden"
    } else {
        $params["NoNewWindow"] = $true
    }
    if ($ArgumentList.Count -gt 0) {
        $params["ArgumentList"] = $ArgumentList
    }
    return Start-Process @params
}

# Asks the process to close on its own. For the Agent and API the caller supplies the
# loopback control endpoint, so hidden-console processes receive a real graceful shutdown
# request instead of an ineffective window-close message. Other GUI processes receive
# taskkill without /F. Force is used only after the wait expires, and is reported.
function Stop-TmOwnedProcess {
    param(
        [pscustomobject]$Process,
        [int]$ProcessId = 0,
        [string]$Label = "process",
        [string]$ShutdownUrl = "",
        [string]$ShutdownToken = "",
        [int]$GracefulTimeoutSeconds = 30
    )
    $targetId = $ProcessId
    if ($Process) {
        $targetId = [int]$Process.Id
    }
    if ($targetId -le 0) { return }
    if (-not (Get-Process -Id $targetId -ErrorAction SilentlyContinue)) { return }

    Write-Host "[INFO] Stopping $Label (PID $targetId)"
    if (-not [string]::IsNullOrWhiteSpace($ShutdownUrl)) {
        $headers = @{}
        if (-not [string]::IsNullOrWhiteSpace($ShutdownToken)) {
            $headers["Authorization"] = "Bearer $ShutdownToken"
        }
        $response = Get-TmHttpRequest -Url $ShutdownUrl -Method "Post" -Headers $headers
        if ($response.StatusCode -eq 202) {
            Write-Host "[INFO] Sent graceful shutdown request to $Label (PID $targetId)."
            $attempts = [Math]::Max(1, $GracefulTimeoutSeconds * 2)
            for ($attempt = 0; $attempt -lt $attempts; $attempt++) {
                if (-not (Get-Process -Id $targetId -ErrorAction SilentlyContinue)) {
                    Write-Host "[PASS] $Label (PID $targetId) exited gracefully."
                    return
                }
                Start-Sleep -Milliseconds 500
            }
            Write-Host "[WARN] $Label (PID $targetId) did not exit within $GracefulTimeoutSeconds s after the graceful request; forcing termination."
            Stop-Process -Id $targetId -Force -ErrorAction SilentlyContinue
            return
        }
        Write-Host "[WARN] Graceful shutdown request for $Label (PID $targetId) failed (HTTP $($response.StatusCode)); trying the process close request."
    }

    # taskkill writes to stderr when it cannot stop a child, which Windows PowerShell 5.1
    # turns into a terminating NativeCommandError under $ErrorActionPreference = "Stop".
    # Run it through cmd with the redirect inside cmd so stderr never reaches PowerShell,
    # letting the graceful wait and the force fallback below actually execute.
    & cmd.exe /c "taskkill /PID $targetId /T >nul 2>&1"
    for ($attempt = 0; $attempt -lt 20; $attempt++) {
        if (-not (Get-Process -Id $targetId -ErrorAction SilentlyContinue)) { return }
        Start-Sleep -Milliseconds 500
    }
    Write-Host "[WARN] $Label (PID $targetId) did not close on its own; forcing termination."
    Stop-Process -Id $targetId -Force -ErrorAction SilentlyContinue
}

# Lists running processes owned by this installation: the executable must live under the
# given directory. This replaces "kill every tm-trading-*.exe on the machine".
function Get-TmOwnedProcesses {
    param([string]$BinDirectory, [string[]]$Names = $script:TmBinaryNames)
    if (-not (Test-Path -LiteralPath $BinDirectory)) { return , @() }
    $root = (Resolve-Path -LiteralPath $BinDirectory).Path.TrimEnd('\')
    $found = @()
    foreach ($name in $Names) {
        foreach ($process in @(Get-CimInstance -ClassName Win32_Process -Filter "Name='$name.exe'" -ErrorAction SilentlyContinue)) {
            $path = $process.ExecutablePath
            if ([string]::IsNullOrWhiteSpace($path)) { continue }
            if ($path.StartsWith("$root\", [System.StringComparison]::OrdinalIgnoreCase)) {
                $found += $process
            }
        }
    }
    return , $found
}

# Waits for GET /api/v1/health to return 200. Reason is "healthy", "exited", or
# "unhealthy". A 200 from GET /api/v1/health/liveness with a non-200 readiness result
# means the process is up but its storage is not ready, which LivenessOk reports.
function Wait-TmApiHealth {
    param(
        [string]$ApiUrl,
        [int]$ProcessId = 0,
        [int]$Attempts = 40
    )
    $lastStatus = 0
    $lastBody = ""
    for ($attempt = 0; $attempt -lt $Attempts; $attempt++) {
        if ($ProcessId -gt 0 -and -not (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) {
            return [pscustomobject]@{
                Healthy = $false
                Reason = "exited"
                StatusCode = $lastStatus
                Body = $lastBody
                LivenessOk = $false
            }
        }
        $health = Get-TmHttpRequest -Url "$ApiUrl/api/v1/health"
        $lastStatus = $health.StatusCode
        $lastBody = $health.Body
        if ($lastStatus -eq 200) {
            return [pscustomobject]@{
                Healthy = $true
                Reason = "healthy"
                StatusCode = 200
                Body = $lastBody
                LivenessOk = $true
            }
        }
        Start-Sleep -Milliseconds 500
    }
    $liveness = Get-TmHttpRequest -Url "$ApiUrl/api/v1/health/liveness"
    return [pscustomobject]@{
        Healthy = $false
        Reason = "unhealthy"
        StatusCode = $lastStatus
        Body = $lastBody
        LivenessOk = $liveness.StatusCode -eq 200
    }
}

# Reads the service snapshots the Host Agent reports through the management API. Uses
# the local user token: an Agent token is a Principal::Agent and cannot read user
# capabilities. Snapshots is $null when the Agent never reported any.
function Get-TmServiceSnapshots {
    param(
        [string]$ApiUrl,
        [string]$Token,
        [int]$ProcessId = 0,
        [int]$Attempts = 40
    )
    if ([string]::IsNullOrWhiteSpace($Token)) {
        return [pscustomobject]@{ Snapshots = $null; Reason = "missing-token"; StatusCode = 0 }
    }
    $headers = @{ Authorization = "Bearer $Token" }
    $lastStatus = 0
    for ($attempt = 0; $attempt -lt $Attempts; $attempt++) {
        if ($ProcessId -gt 0 -and -not (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) {
            return [pscustomobject]@{ Snapshots = $null; Reason = "agent-exited"; StatusCode = $lastStatus }
        }
        $response = Get-TmHttpRequest -Url "$ApiUrl/api/v1/services" -Headers $headers
        $lastStatus = $response.StatusCode
        if ($lastStatus -eq 200) {
            # ConvertFrom-Json on a JSON array '[]' yields $null, and @($null) has Count = 1
            # in Windows PowerShell 5.1. Inspect the raw body and filter nulls so an empty
            # Agent report keeps polling instead of being mistaken for a real snapshot.
            $raw = [string]$response.Body
            if ($raw -and $raw.Trim() -ne "" -and $raw.Trim() -ne "[]") {
                $parsed = @($raw | ConvertFrom-Json) | Where-Object { $_ -ne $null }
                if ($parsed.Count -gt 0) {
                    return [pscustomobject]@{ Snapshots = $parsed; Reason = "reported"; StatusCode = 200 }
                }
            }
        }
        Start-Sleep -Milliseconds 500
    }
    return [pscustomobject]@{ Snapshots = $null; Reason = "no-snapshots"; StatusCode = $lastStatus }
}

# Prints one line per service snapshot. Desired state, observed state and readiness are
# shown separately on purpose: a running worker that is NotReady is not a healthy worker.
function Show-TmServiceSnapshots {
    param($Snapshots, [string]$RecoverCommand = ".\scripts\dev.ps1 -RecoverWorker <service-instance-id>")
    $blocked = @()
    foreach ($snapshot in $Snapshots) {
        $line = "  {0}: desired={1} observed={2} readiness={3} alive={4} restarts={5}" -f `
            $snapshot.service_instance_id, $snapshot.desired_state, $snapshot.observed_state, `
            $snapshot.readiness, $snapshot.process_alive, $snapshot.restart_count
        if ($snapshot.retry_blocked) {
            $line += " retry_blocked=true"
            $blocked += $snapshot.service_instance_id
        }
        Write-Host $line
    }
    if ($blocked.Count -gt 0) {
        Write-Host ("[WARN] Blocked workers: {0}" -f ($blocked -join ", "))
        Write-Host "[INFO] Recover one with: $RecoverCommand"
    }
}

# Names the executables missing from a build or package directory. An empty result means
# the inventory is complete.
function Test-TmBinaryInventory {
    param([string]$Directory, [string[]]$Names = $script:TmBinaryNames, [string]$Extension = "")
    $missing = @()
    foreach ($name in $Names) {
        if (-not (Test-Path -LiteralPath (Join-Path $Directory "$name$Extension"))) {
            $missing += $name
        }
    }
    return , $missing
}

# Resolves the two directories the Host Agent needs: the directory holding every worker
# executable, and the Agent state directory that must not live inside the bin directory
# and must survive between runs.
function Get-TmAgentDirectories {
    param(
        [string]$WorkerDirectory,
        [string]$StateDirectory,
        [string]$DefaultWorkerDirectory,
        [string]$DefaultStateDirectory
    )
    $worker = $WorkerDirectory
    if ([string]::IsNullOrWhiteSpace($worker)) {
        $worker = Get-TmEnvValue -Name "TM_WORKER_DIR" -Default $DefaultWorkerDirectory
    }
    $state = $StateDirectory
    if ([string]::IsNullOrWhiteSpace($state)) {
        $state = Get-TmEnvValue -Name "TM_AGENT_STATE_DIR" -Default $DefaultStateDirectory
    }
    return [pscustomobject]@{ Worker = $worker; State = $state }
}
