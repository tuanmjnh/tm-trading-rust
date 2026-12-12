<#
.SYNOPSIS
    Canonical environment-file loader for every Windows launcher in this repository.

.DESCRIPTION
    This is the only .env parser used by Windows scripts. Launchers and package scripts
    must dot-source this file instead of writing their own parser, and a .cmd launcher
    calls PowerShell so a double-click run and a terminal run read the same configuration.

    Documented parsing policy:
      - The file is read as UTF-8 and an optional byte-order mark is discarded.
      - Blank lines and lines whose first non-whitespace character is '#' are ignored.
      - A leading 'export ' prefix is accepted and removed (case-insensitive).
      - Only the first '=' on a line is a delimiter, so any later '=' stays in the value.
      - A value is trimmed. A single pair of matching surrounding quotes is removed.
        Interior quotes, spaces, '#' and '=' are literal: there is no inline-comment rule,
        so a secret may contain '#' without being silently truncated.
      - A variable name must match ^[A-Za-z_][A-Za-z0-9_]*$. An empty name, a missing
        delimiter, or an invalid name fails with the 1-based line number.
      - A repeated name keeps the last definition and reports both line numbers by name.
      - Values are never written to a stream. Errors name a variable, never its value.

    Documented precedence:
      process environment > .env file > safe default supplied by the caller.

    The loader sets only the variables found in the file. It does not invent worker or
    provider settings, so a launcher that wants a value must ask for it by name and pass
    its own default. Worker environments stay narrowed by the Host Agent allowlists.

.EXAMPLE
    . (Join-Path $PSScriptRoot 'lib\load-env.ps1')
    Import-TmEnv -BaseDirectory $RepoRoot
    Get-TmEnvValue -Name TM_TRADING_API_URL -Default 'http://127.0.0.1:8787'
#>

$script:TmEnvNamePattern = '^[A-Za-z_][A-Za-z0-9_]*$'
$script:TmEnvExitConfiguration = 78

function Stop-TmEnvConfiguration {
    <#
    .SYNOPSIS
        Raises a configuration failure whose message already carries the [ERROR] marker.
    .DESCRIPTION
        A launcher that catches the failure still reports the marker, and a launcher that
        does not catch it shows the same text the POSIX loader writes to stderr. Only a
        variable name, a line number or a path is ever carried in the message.
    #>
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Message)

    throw "[ERROR] $Message"
}

function Test-TmEnvSecretName {
    <#
    .SYNOPSIS
        True when a variable name looks like a credential and must never be printed.
    #>
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Name)

    return $Name -match '(?i)(TOKEN|SECRET|PASSWORD|PASSPHRASE|CREDENTIAL|AUTH|APIKEY|API_KEY|KEY|DSN|URI)$'
}

function Get-TmEnvFile {
    <#
    .SYNOPSIS
        Resolves the environment file from a predictable location.
    .DESCRIPTION
        An explicit -EnvFile wins and must exist. Otherwise the search starts at
        -StartDirectory and walks toward the drive root looking for a file named '.env'.
    #>
    [CmdletBinding()]
    param(
        [string]$EnvFile,
        [string]$StartDirectory = (Get-Location -PSProvider FileSystem).ProviderPath
    )

    if (-not [string]::IsNullOrWhiteSpace($EnvFile)) {
        $resolved = $EnvFile
        if (-not [System.IO.Path]::IsPathRooted($resolved)) {
            $resolved = Join-Path $StartDirectory $resolved
        }
        $full = [System.IO.Path]::GetFullPath($resolved)
        return [pscustomobject]@{
            Path     = $full
            Exists   = (Test-Path -LiteralPath $full -PathType Leaf)
            Explicit = $true
        }
    }

    $current = [System.IO.Path]::GetFullPath($StartDirectory)
    while (-not [string]::IsNullOrWhiteSpace($current)) {
        $candidate = Join-Path $current '.env'
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return [pscustomobject]@{
                Path     = [System.IO.Path]::GetFullPath($candidate)
                Exists   = $true
                Explicit = $false
            }
        }
        $parent = Split-Path -Parent $current
        if ([string]::IsNullOrWhiteSpace($parent) -or $parent -eq $current) {
            break
        }
        $current = $parent
    }

    return [pscustomobject]@{
        Path     = (Join-Path ([System.IO.Path]::GetFullPath($StartDirectory)) '.env')
        Exists   = $false
        Explicit = $false
    }
}

function Read-TmEnvFile {
    <#
    .SYNOPSIS
        Parses one environment file and returns its names, values and line numbers.
    #>
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Path)

    $text = [System.IO.File]::ReadAllText($Path, (New-Object System.Text.UTF8Encoding($false)))
    $lines = $text -split "`r?`n"

    $values = [ordered]@{}
    $origins = [ordered]@{}
    $duplicates = @()
    $lineNumber = 0

    foreach ($line in $lines) {
        $lineNumber++
        $entry = $line.Trim()
        if ($entry.Length -eq 0) { continue }
        if ($entry.StartsWith('#')) { continue }

        if ($entry.StartsWith('export ', [System.StringComparison]::OrdinalIgnoreCase)) {
            $entry = $entry.Substring(7).TrimStart()
        }

        $delimiter = $entry.IndexOf('=')
        if ($delimiter -lt 0) {
            Stop-TmEnvConfiguration "Configuration file '$Path' line $lineNumber : missing '=' delimiter."
        }

        $name = $entry.Substring(0, $delimiter).Trim()
        $rawValue = $entry.Substring($delimiter + 1)

        if ($name.Length -eq 0) {
            Stop-TmEnvConfiguration "Configuration file '$Path' line $lineNumber : empty variable name."
        }
        if ($name -notmatch $script:TmEnvNamePattern) {
            Stop-TmEnvConfiguration "Configuration file '$Path' line $lineNumber : invalid variable name '$name'."
        }

        $value = $rawValue.Trim()
        if ($value.Length -ge 2) {
            $first = $value[0]
            $last = $value[$value.Length - 1]
            $quoted = ($first -eq '"' -and $last -eq '"') -or ($first -eq "'" -and $last -eq "'")
            if ($quoted) {
                $value = $value.Substring(1, $value.Length - 2)
            }
        }

        if ($values.Contains($name)) {
            $duplicates += [pscustomobject]@{
                Name     = $name
                Replaced = $origins[$name]
                Kept     = $lineNumber
            }
        }

        $values[$name] = $value
        $origins[$name] = $lineNumber
    }

    return [pscustomobject]@{
        Path       = [System.IO.Path]::GetFullPath($Path)
        Values     = $values
        Origins    = $origins
        Duplicates = $duplicates
    }
}

function Import-TmEnv {
    <#
    .SYNOPSIS
        Loads an environment file into the current process without overriding it.
    .DESCRIPTION
        Process environment > .env. A name already present in the process environment is
        reported as shadowed and left untouched, so a launcher can override a file value
        without editing the file.
    #>
    [CmdletBinding()]
    param(
        [string]$EnvFile,
        [string]$BaseDirectory = (Get-Location -PSProvider FileSystem).ProviderPath,
        [switch]$Quiet
    )

    $file = Get-TmEnvFile -EnvFile $EnvFile -StartDirectory $BaseDirectory

    if (-not $file.Exists) {
        if ($file.Explicit) {
            Stop-TmEnvConfiguration "Configuration file not found: $($file.Path)"
        }
        return [pscustomobject]@{
            Path       = $file.Path
            Found      = $false
            Applied    = @()
            Shadowed   = @()
            Duplicates = @()
        }
    }

    $parsed = Read-TmEnvFile -Path $file.Path
    $applied = @()
    $shadowed = @()

    foreach ($name in @($parsed.Values.Keys)) {
        if (Test-Path -LiteralPath "env:$name") {
            $shadowed += $name
            continue
        }
        Set-Item -LiteralPath "env:$name" -Value $parsed.Values[$name]
        $applied += $name
    }

    if (-not $Quiet) {
        Write-Host "[OK] Loaded $($applied.Count) configuration value(s) from $($parsed.Path)" -ForegroundColor Green
        foreach ($duplicate in $parsed.Duplicates) {
            Write-Host "[WARN] $($duplicate.Name) is defined twice (line $($duplicate.Replaced), kept line $($duplicate.Kept))." -ForegroundColor DarkYellow
        }
        if ($shadowed.Count -gt 0) {
            Write-Host "[INFO] Kept the process environment for: $($shadowed -join ', ')" -ForegroundColor DarkGray
        }
    }

    return [pscustomobject]@{
        Path       = $parsed.Path
        Found      = $true
        Applied    = $applied
        Shadowed   = $shadowed
        Duplicates = $parsed.Duplicates
    }
}

function Get-TmEnvValue {
    <#
    .SYNOPSIS
        Reads one variable from the process environment, or returns the caller default.
    .DESCRIPTION
        An unset or empty value is treated as absent so a blank line in '.env' falls back
        to the documented default instead of an empty string.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Name,
        [AllowEmptyString()][string]$Default = ''
    )

    $item = Get-Item -LiteralPath "env:$Name" -ErrorAction SilentlyContinue
    $current = if ($item) { [string]$item.Value } else { '' }
    if ([string]::IsNullOrWhiteSpace($current)) {
        return $Default
    }
    return $current
}

function Test-TmEnvMissing {
    <#
    .SYNOPSIS
        Returns the required names that have no value. Values are never returned.
    #>
    [CmdletBinding()]
    param([Parameter(Mandatory)][string[]]$Names)

    $missing = @()
    foreach ($name in $Names) {
        $item = Get-Item -LiteralPath "env:$name" -ErrorAction SilentlyContinue
        $current = if ($item) { [string]$item.Value } else { '' }
        if ([string]::IsNullOrWhiteSpace($current)) {
            $missing += $name
        }
    }
    return , $missing
}

function Assert-TmEnvRequired {
    <#
    .SYNOPSIS
        Stops with the standard configuration exit code when a required name is absent.
    .DESCRIPTION
        Every report names the variable only. A missing secret must never be printed with
        a value, a hint at its length, or a copy of a nearby literal.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string[]]$Names,
        [string]$Context = 'the requested run',
        [switch]$Quiet
    )

    $missing = Test-TmEnvMissing -Names $Names
    if ($missing.Count -eq 0) {
        return $true
    }

    if (-not $Quiet) {
        foreach ($name in $missing) {
            Write-Host "[ERROR] $name is not set. Define it in .env for $Context." -ForegroundColor Red
        }
    }
    return $false
}

function Get-TmEnvSummary {
    <#
    .SYNOPSIS
        Prints 'NAME=value' for benign variables and 'NAME=[set]' for credential-shaped ones.
    #>
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string[]]$Names
    )

    $lines = @()
    foreach ($name in $Names) {
        $value = Get-TmEnvValue -Name $name -Default ''
        if ([string]::IsNullOrWhiteSpace($value)) {
            $lines += "  $name = [not set]"
        } elseif (Test-TmEnvSecretName -Name $name) {
            $lines += "  $name = [set]"
        } else {
            $lines += "  $name = $value"
        }
    }
    return $lines
}

function Write-TmEnvConfigurationFailure {
    <#
    .SYNOPSIS
        Reports a configuration failure and returns the process exit code 78.
    #>
    [CmdletBinding()]
    param([Parameter(Mandatory)][string]$Message)

    Write-Host "[ERROR] $Message" -ForegroundColor Red
    return $script:TmEnvExitConfiguration
}
