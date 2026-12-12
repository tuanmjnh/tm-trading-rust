<#
.SYNOPSIS
    Tests for scripts/lib/load-env.ps1. Run with:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\tests\load-env.ps1

.DESCRIPTION
    These checks are the Windows mirror of scripts/tests/load-env.sh: the same fixtures,
    the same expected text, and the same exit code 78 expectations. A case that passes in
    one loader and fails in the other is a loader defect, not a harness defect.

    Values are asserted through $env: names. The harness never writes a fixture value into
    a comparison string for a credential-shaped name, so a defect cannot leak a secret into
    this file or its output.
#>

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
. (Join-Path $RepoRoot 'lib\load-env.ps1')

$fixtures = Join-Path ([System.IO.Path]::GetTempPath()) ('tm-load-env-tests-' + [Guid]::NewGuid().ToString('N'))
# A second tree holds the cases that must see no .env in any ancestor.
$isolated = Join-Path ([System.IO.Path]::GetTempPath()) ('tm-load-env-isolated-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $fixtures | Out-Null
New-Item -ItemType Directory -Force -Path $isolated | Out-Null

# Names any fixture can define. Cleared before every case so one case cannot read
# another case's environment, and a shadowing case starts from a known state.
$FixtureNames = @(
    'TM_TRADING_API_URL', 'EXPORTED_NAME', 'SPACED_NAME', 'QUOTED', 'SINGLE_QUOTED',
    'RAW', 'NO_INLINE', 'DUPLICATED', 'TM_TRADING_LOCALE', 'A', 'NO_TRAILING',
    'BLANK_NAME', 'TOKEN_NAME', 'PRESENT_TOKEN', 'SUMMARY_TOKEN'
)

$script:Checks = 0
$script:Failures = 0

function Write-Report {
    param(
        [Parameter(Mandatory)][string]$Label,
        [Parameter(Mandatory)][string]$Expected,
        [Parameter(Mandatory)][string]$Observed
    )

    $script:Checks++
    if ($Expected -eq $Observed) {
        Write-Host "PASS  $Label" -ForegroundColor Green
        return
    }
    Write-Host "FAIL  $Label" -ForegroundColor Red
    Write-Host "      expected: [$Expected]"
    Write-Host "      observed: [$Observed]"
    $script:Failures++
}

function Write-Fixture {
    <#
    .SYNOPSIS
        Writes a fixture as UTF-8 bytes. The no-byte-order-mark encoding keeps every
        fixture predictable, and -RawBytes lets a case inject a real BOM.
    #>
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][AllowEmptyString()][string]$Content
    )

    $path = Join-Path $fixtures $Name
    [System.IO.File]::WriteAllText($path, $Content, (New-Object System.Text.UTF8Encoding($false)))
    return $path
}

function Invoke-Captured {
    <#
    .SYNOPSIS
        Runs a loader call and separates what it reported from what it returned.
    .DESCRIPTION
        Write-Host lines arrive on the information stream, and a function's return value
        arrives on the success stream. Merging both through one pipeline keeps the order
        of the reports, then splits them by type, so a check can compare the report text
        and the returned value of the same call. A thrown configuration failure is caught
        here so one failing fixture cannot stop the rest of the suite.
    #>
    param([Parameter(Mandatory)][scriptblock]$Body)

    $merged = @()
    $code = 0
    $thrown = $null
    try {
        $merged = @(& $Body 6>&1)
    } catch {
        # Loader failures carry their own marker, so the message is reported as-is.
        $thrown = [string]$_.Exception.Message
        $code = $script:TmEnvExitConfiguration
    }

    $reported = @($merged | Where-Object {
        $_ -is [System.Management.Automation.InformationRecord]
    } | ForEach-Object { [string]$_.MessageData })
    $returned = @($merged | Where-Object {
        $_ -isnot [System.Management.Automation.InformationRecord]
    })

    $text = $reported -join "`n"
    if ($null -ne $thrown) {
        $text = if ($text.Length -eq 0) { $thrown } else { "$text`n$thrown" }
    }

    return [pscustomobject]@{
        Text     = $text
        Returned = $returned
        Code     = $code
    }
}

function Run-Case {
    <#
    .SYNOPSIS
        Loads one fixture in this process from a known environment state.
    .DESCRIPTION
        Import-TmEnv writes into the process environment, so a case cannot run in a child
        process. Every fixture name is cleared first so one case cannot read another's
        values, and a shadowing case then sets its own process value.
    #>
    param(
        [AllowEmptyString()][string]$Shadow,
        [AllowEmptyString()][string]$EnvFile
    )

    foreach ($name in $FixtureNames) {
        Remove-Item -LiteralPath "env:$name" -ErrorAction SilentlyContinue
    }
    if (-not [string]::IsNullOrWhiteSpace($Shadow)) {
        $split = $Shadow.Split('=', 2)
        Set-Item -LiteralPath "env:$($split[0])" -Value $split[1]
    }

    return Invoke-Captured { Import-TmEnv -BaseDirectory $fixtures -EnvFile $EnvFile }
}

# 1 - Blank lines, comment lines, and an export prefix are handled.
$null = Write-Fixture 'basic.env' @'
# A leading comment

TM_TRADING_API_URL=http://127.0.0.1:8787
   # An indented comment
export EXPORTED_NAME=kept
  SPACED_NAME  =  padded value
'@
$null = Run-Case '' 'basic.env'
Write-Report 'comment and blank lines skipped, export prefix removed' `
    'http://127.0.0.1:8787|kept|padded value' `
    "$($env:TM_TRADING_API_URL)|$($env:EXPORTED_NAME)|$($env:SPACED_NAME)"

# 2 - Only the first '=' is a delimiter, and quotes are removed as one pair.
$null = Write-Fixture 'values.env' @'
QUOTED="quoted value with = inside"
SINGLE_QUOTED='single quoted'
RAW=a=b=c
'@
$null = Run-Case '' 'values.env'
Write-Report "first '=' only, quoted pair removed" `
    'quoted value with = inside|single quoted|a=b=c' `
    "$($env:QUOTED)|$($env:SINGLE_QUOTED)|$($env:RAW)"

# 3 - A '#' inside a value is literal: a secret is never truncated.
$null = Write-Fixture 'inline.env' 'NO_INLINE=first#second'
$null = Run-Case '' 'inline.env'
Write-Report 'no inline-comment truncation' 'first#second' "$($env:NO_INLINE)"

# 4 - A repeated name keeps the last definition, and reports both line numbers by name.
$null = Write-Fixture 'dup.env' "DUPLICATED=first$([Environment]::NewLine)DUPLICATED=second"
$case = Run-Case '' 'dup.env'
$result = $case.Returned[0]
Write-Report 'duplicate name keeps the last definition' 'second' "$($env:DUPLICATED)"
$duplicateText = (@($result.Duplicates) | ForEach-Object { "$($_.Name)|$($_.Replaced)|$($_.Kept)" }) -join ';'
Write-Report 'duplicate lines reported by name' 'DUPLICATED|1|2' $duplicateText
Write-Report 'duplicate report text matches the POSIX loader' `
    "[OK] Loaded 1 configuration value(s) from $fixtures\dup.env`n[WARN] DUPLICATED is defined twice (line 1, kept line 2)." `
    $case.Text

# 5 - The process environment wins over the file and is left untouched.
$null = Run-Case 'TM_TRADING_API_URL=from-process' 'basic.env'
Write-Report 'process environment shadows the file' 'from-process' "$($env:TM_TRADING_API_URL)"

# 6 - A missing-delimiter line fails with its line number and exits 78.
$null = Write-Fixture 'nodelim.env' "TM_TRADING_LOCALE=vi$([Environment]::NewLine)this line has no delimiter"
$case = Run-Case '' 'nodelim.env'
Write-Report 'missing delimiter reported by line number' `
    "[ERROR] Configuration file '$fixtures\nodelim.env' line 2 : missing '=' delimiter.|78" `
    "$($case.Text)|$($case.Code)"

# 7 - An empty name fails with its line number.
$null = Write-Fixture 'emptyname.env' '=value with no name'
$case = Run-Case '' 'emptyname.env'
Write-Report 'empty variable name reported by line number' `
    "[ERROR] Configuration file '$fixtures\emptyname.env' line 1 : empty variable name.|78" `
    "$($case.Text)|$($case.Code)"

# 8 - An invalid name fails with its line number, never its value.
$null = Write-Fixture 'badname.env' "TM_TRADING_LOCALE=vi$([Environment]::NewLine)BAD NAME=value"
$case = Run-Case '' 'badname.env'
Write-Report 'invalid variable name reported by line number' `
    "[ERROR] Configuration file '$fixtures\badname.env' line 2 : invalid variable name 'BAD NAME'.|78" `
    "$($case.Text)|$($case.Code)"

# 8b - A malformed file leaves no name applied, so a launcher cannot start half-configured.
$case = Run-Case '' 'badname.env'
$setNames = @($FixtureNames | Where-Object { Test-Path -LiteralPath "env:$_" })
Write-Report 'invalid file leaves the environment untouched' 'False|0' `
    "$(Test-Path -LiteralPath 'env:TM_TRADING_LOCALE')|$($setNames.Count)"
Write-Host "      info: $($setNames -join ', ') set after the failed load" -ForegroundColor DarkGray

# 9 - A single-character name is valid.
$null = Write-Fixture 'short.env' 'A=alpha'
$null = Run-Case '' 'short.env'
Write-Report 'single-character variable name accepted' 'alpha' "$($env:A)"

# 10 - A CRLF file parses, and a UTF-8 BOM on the first line does not poison the name.
$bomPath = Join-Path $fixtures 'crlf.env'
$bomText = "TM_TRADING_LOCALE=vi`r`nSPACED_NAME=ok`r`n"
[System.IO.File]::WriteAllBytes($bomPath, ([byte[]](0xEF, 0xBB, 0xBF)) + [System.Text.Encoding]::UTF8.GetBytes($bomText))
$null = Run-Case '' 'crlf.env'
Write-Report 'UTF-8 BOM and CRLF tolerated' 'vi|ok' "$($env:TM_TRADING_LOCALE)|$($env:SPACED_NAME)"

# 11 - A file with no trailing newline on its last line is still parsed.
$null = Write-Fixture 'noeol.env' 'NO_TRAILING=yes'
$null = Run-Case '' 'noeol.env'
Write-Report 'last line without a newline parsed' 'yes' "$($env:NO_TRAILING)"

# 12 - An explicit file that does not exist fails by path.
$case = Run-Case '' 'nope.env'
Write-Report 'missing explicit file reported by path' `
    "[ERROR] Configuration file not found: $fixtures\nope.env|78" `
    "$($case.Text)|$($case.Code)"

# 13 - An implicit search finds the nearest .env by walking upward from the start directory.
$nested = Join-Path $fixtures 'nested\deeper'
New-Item -ItemType Directory -Force -Path $nested | Out-Null
$null = Write-Fixture '.env' 'TM_TRADING_LOCALE=nn'
foreach ($name in $FixtureNames) {
    Remove-Item -LiteralPath "env:$name" -ErrorAction SilentlyContinue
}
$found = Import-TmEnv -BaseDirectory $nested -Quiet
Write-Report 'nearest .env found by walking upward' "nn|$found.Path" "$($env:TM_TRADING_LOCALE)|$found.Path"

# The miss must be searched from a tree that holds no .env at all, otherwise the
# walk finds the fixture .env created above and the case proves nothing.
$emptyDir = Join-Path $isolated 'emptydir'
New-Item -ItemType Directory -Force -Path $emptyDir | Out-Null
$miss = Import-TmEnv -BaseDirectory $emptyDir -Quiet
Write-Report 'no .env anywhere is not an error' 'False|0' "$($miss.Found)|$($miss.Applied.Count)"

# 14 - Get-TmEnvValue applies the caller default for a blank value.
$null = Write-Fixture 'blank.env' "BLANK_NAME=$([Environment]::NewLine)TM_TRADING_LOCALE=vi"
$null = Run-Case '' 'blank.env'
Write-Report 'blank value falls back to the caller default' 'fallback-value|vi' `
    "$(Get-TmEnvValue -Name BLANK_NAME -Default 'fallback-value')|$(Get-TmEnvValue -Name TM_TRADING_LOCALE -Default 'de')"

# 15 - A blank value from the file still counts as missing.
$null = Write-Fixture 'secrets.env' 'TOKEN_NAME='
$null = Run-Case '' 'secrets.env'
$captured = Invoke-Captured { Assert-TmEnvRequired -Names @('TOKEN_NAME') -Context 'local startup' }
# Assert-TmEnvRequired returns $false when a required name has no value, and the report
# names the variable only.
$missingText = $captured.Text
Write-Report 'blank value reported as missing' `
    '[ERROR] TOKEN_NAME is not set. Define it in .env for local startup.|False' `
    "$missingText|$($captured.Returned[0])"

# 15b - Required-name checks report names only, never values, and reveal nothing when present.
$null = Write-Fixture 'present.env' 'PRESENT_TOKEN=not-printed'
$null = Run-Case '' 'present.env'
# A name that has a value must pass and report nothing at all.
$captured = Invoke-Captured { Assert-TmEnvRequired -Names @('PRESENT_TOKEN') }
Write-Report 'present required name passes and reveals nothing' 'True|' `
    "$($captured.Returned[0])|$($captured.Text)"

# 16 - The summary prints [set] for credential-shaped names.
$null = Write-Fixture 'summary.env' "SUMMARY_TOKEN=not-printed$([Environment]::NewLine)TM_TRADING_LOCALE=vi"
$null = Run-Case '' 'summary.env'
$summaryText = (Get-TmEnvSummary -Names @('SUMMARY_TOKEN', 'TM_TRADING_LOCALE', 'MISSING_NAME')) -join "`n"
Write-Report 'summary redacts credential-shaped values' `
    "  SUMMARY_TOKEN = [set]`n  TM_TRADING_LOCALE = vi`n  MISSING_NAME = [not set]" `
    $summaryText

Write-Host ''
if ($script:Failures -eq 0) {
    Write-Host "PASS  load-env.ps1: $script:Checks checks passed" -ForegroundColor Green
    Remove-Item -LiteralPath $fixtures -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $isolated -Recurse -Force -ErrorAction SilentlyContinue
    exit 0
}
Write-Host "FAIL  load-env.ps1: $script:Failures of $script:Checks checks failed" -ForegroundColor Red
exit 1
