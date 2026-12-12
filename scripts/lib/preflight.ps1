#Requires -Version 5.1
<#
    Shared preflight checks for the Windows launchers.

    Dot-source this file after scripts\lib\load-env.ps1 and scripts\lib\runtime.ps1:

        . (Join-Path $PSScriptRoot 'lib\load-env.ps1')
        . (Join-Path $PSScriptRoot 'lib\runtime.ps1')
        . (Join-Path $PSScriptRoot 'lib\preflight.ps1')

    start-all-services.ps1 and doctor.ps1 read the same answers about the same machine
    from here, so a prerequisite cannot be reported one way by the launcher and another
    way by the doctor.

    A preflight is not a readiness signal. Nothing here decides whether a service is
    ready; GET /api/v1/health does. A preflight names a prerequisite before a process
    starts, so a failure points at the prerequisite instead of at a process.

    Diagnostics never carry a secret. A connection URI is reported as host and port,
    with the userinfo between the scheme and the host dropped rather than masked.
#>

# The Edge Update client key WebView2 registers itself under. apps\desktop\src\
# webview2_check.rs reads these three locations in this order, so a launcher and the
# application agree on what "installed" means. The syntax differs on purpose: the Rust
# check hands the key to reg.exe, while this reads through the PowerShell registry
# provider, which needs the drive form and does not redirect a 64-bit process into the
# WOW6432Node view. Keeping all three locations in the same order is what preserves the
# parity.
$script:TmWebView2ClientKey = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$script:TmWebView2RegistryKeys = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$script:TmWebView2ClientKey",
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$script:TmWebView2ClientKey",
    "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$script:TmWebView2ClientKey"
)
$script:TmMinimumWebView2Major = 100

# Returns the registered WebView2 Evergreen version, or an empty string when no
# location carries one. An empty string is a prerequisite failure, not a crash.
function Get-TmWebView2Version {
    foreach ($key in $script:TmWebView2RegistryKeys) {
        $value = (Get-ItemProperty -LiteralPath $key -Name pv -ErrorAction SilentlyContinue).pv
        if (-not [string]::IsNullOrWhiteSpace($value)) {
            return ([string]$value).Trim()
        }
    }
    return ""
}

# Splits the major version out of a WebView2 version string such as 157.0.4341.60.
function Get-TmVersionMajor {
    param([string]$Version)
    if ($Version -match '^(\d+)') {
        return [int]$Matches[1]
    }
    return 0
}

# Confirms the account running the launcher can create and write this directory. The
# probe file is removed again, so a writability check never leaves state behind.
function Test-TmDirectoryWritable {
    param([string]$Directory)
    try {
        New-Item -ItemType Directory -Path $Directory -Force | Out-Null
        $probe = Join-Path $Directory '.write-probe'
        Set-Content -LiteralPath $probe -Value 'probe' -ErrorAction Stop
        Remove-Item -LiteralPath $probe -Force -ErrorAction Stop
        return $true
    } catch {
        return $false
    }
}

# Splits a connection URI into scheme, host and port. Everything between the scheme
# and the host is discarded, because that is where a MongoDB URI carries its
# credential. Replica-set and multi-host URIs report the first host.
function Get-TmUriEndpoint {
    param([string]$Uri)
    if ([string]::IsNullOrWhiteSpace($Uri)) {
        return $null
    }
    $rest = $Uri
    $scheme = ''
    if ($rest -match '^([A-Za-z][A-Za-z0-9+.-]*)://') {
        $scheme = $Matches[1]
        $rest = $rest.Substring($Matches[0].Length)
    }
    $authority = ($rest -split '[/?#]')[0]
    $hostList = $authority.Substring($authority.LastIndexOf('@') + 1)
    $first = ($hostList -split ',')[0]
    $hostName = $first
    $port = ''
    if ($first.StartsWith('[')) {
        $end = $first.IndexOf(']')
        if ($end -gt 0) {
            $hostName = $first.Substring(0, $end + 1)
            $tail = $first.Substring($end + 1)
            if ($tail.StartsWith(':')) {
                $port = $tail.Substring(1)
            }
        }
    } else {
        $parts = $first -split ':'
        $hostName = $parts[0]
        if ($parts.Count -gt 1) {
            $port = $parts[1]
        }
    }
    return [pscustomobject]@{ Scheme = $scheme; Host = $hostName; Port = $port }
}

# Reports whether a TCP endpoint accepts a connection within the timeout. MongoDB
# accepting a socket does not mean the API is ready, and no caller here uses this as
# a readiness signal.
function Test-TmTcpEndpoint {
    param([string]$HostName, [int]$Port, [int]$TimeoutMs = 3000)
    if ([string]::IsNullOrWhiteSpace($HostName) -or $Port -le 0) {
        return $false
    }
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $async = $client.BeginConnect($HostName, $Port, $null, $null)
        if (-not $async.AsyncWaitHandle.WaitOne($TimeoutMs)) {
            return $false
        }
        $client.EndConnect($async)
        return $true
    } catch {
        return $false
    } finally {
        $client.Close()
    }
}

# Runs the prerequisite checks that every process start shares and returns one row per
# check. A row reports Status, Check and Detail; Status is PASS, WARN or FAIL. The
# caller decides whether a WARN is acceptable, so this function never exits.
function Invoke-TmPreflight {
    param(
        [string]$BinDirectory,
        [string]$DataDirectory,
        [string]$LogDirectory,
        [bool]$NeedsDesktop = $true
    )
    $rows = @()

    $missing = Test-TmBinaryInventory -Directory $BinDirectory -Extension '.exe'
    if ($missing.Count -eq 0) {
        $rows += [pscustomobject]@{ Status = 'PASS'; Check = 'Binary inventory'; Detail = "$($script:TmBinaryNames.Count) of $($script:TmBinaryNames.Count) executables in $BinDirectory" }
    } else {
        $rows += [pscustomobject]@{ Status = 'FAIL'; Check = 'Binary inventory'; Detail = "Missing: $($missing -join ', ')" }
    }

    if ($NeedsDesktop) {
        $webView2 = Get-TmWebView2Version
        if ($webView2 -eq '') {
            $rows += [pscustomobject]@{ Status = 'FAIL'; Check = 'WebView2 runtime'; Detail = 'Not registered. Install the Microsoft Edge WebView2 Evergreen Bootstrapper.' }
        } elseif ((Get-TmVersionMajor -Version $webView2) -lt $script:TmMinimumWebView2Major) {
            $rows += [pscustomobject]@{ Status = 'WARN'; Check = 'WebView2 runtime'; Detail = "$webView2 is below the recommended major $script:TmMinimumWebView2Major" }
        } else {
            $rows += [pscustomobject]@{ Status = 'PASS'; Check = 'WebView2 runtime'; Detail = $webView2 }
        }
    }

    foreach ($directory in @($DataDirectory, $LogDirectory)) {
        if (Test-TmDirectoryWritable -Directory $directory) {
            $rows += [pscustomobject]@{ Status = 'PASS'; Check = 'Writable directory'; Detail = $directory }
        } else {
            $rows += [pscustomobject]@{ Status = 'FAIL'; Check = 'Writable directory'; Detail = "Cannot create or write $directory" }
        }
    }

    return , $rows
}
