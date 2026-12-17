#Requires -Version 5.1
<#
.SYNOPSIS
    Checks that every environment variable name referenced in Rust source is documented.
.DESCRIPTION
    Scans quoted TM_* and RUST_LOG names in apps/, workers/ and crates/ and compares them
    with docs/configuration/environment-variables.md and .env.example. A documented
    wildcard such as TM_TRADING_AI_* covers names with that prefix. Test-only fixture
    names are listed in -Ignore and are not reported. Read-only; exits 1 when a name
    in source has no documentation entry.
#>

[CmdletBinding()]
param(
    [string]$Root = ""
)

$ErrorActionPreference = "Stop"

if ($Root -eq "") {
    $Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
}

# Test-only fixture names and config-crate test aliases. They are not part of the
# runtime configuration surface.
$Ignore = @(
    "TM_API_BIND",
    "TM_CLAIM",
    "TM_TEST_AI_KEY",
    "TM_TRADING_AI_PRIMARY_KEY",
    "TM_TRADING_AI_SECRET_PRIMARY",
    "TM_TRADING_AI_TEST_KEY",
    "TM_TRADING_AI_TEST_UNSET_KEY_7F3A",
    "TM_TRADING_LOG_FORMAT"
)

$docsFile = Join-Path $Root "docs\configuration\environment-variables.md"
$exampleFile = Join-Path $Root ".env.example"
$docText = ""
foreach ($file in @($docsFile, $exampleFile)) {
    if (-not (Test-Path $file)) {
        Write-Host "[FAIL] Missing documentation file: $file" -ForegroundColor Red
        exit 1
    }
    $docText += "`n" + (Get-Content -Raw -Path $file)
}

$documented = New-Object System.Collections.Generic.HashSet[string]
foreach ($match in [regex]::Matches($docText, '\b(TM_[A-Z0-9_]+|RUST_LOG)\b')) {
    [void]$documented.Add($match.Groups[1].Value)
}
$wildcardPrefixes = @()
foreach ($name in $documented) {
    if ($name.EndsWith("_")) {
        $wildcardPrefixes += $name
    }
}

$sourceNames = New-Object System.Collections.Generic.HashSet[string]
foreach ($dir in @("apps", "workers", "crates")) {
    $path = Join-Path $Root $dir
    if (-not (Test-Path $path)) { continue }
    $files = Get-ChildItem -Path $path -Recurse -Filter "*.rs" -File
    foreach ($file in $files) {
        $text = Get-Content -Raw -Path $file.FullName
        foreach ($match in [regex]::Matches($text, '"(TM_[A-Z0-9_]+|RUST_LOG)"')) {
            [void]$sourceNames.Add($match.Groups[1].Value)
        }
    }
}

$missing = @()
foreach ($name in ($sourceNames | Sort-Object)) {
    if ($Ignore -contains $name) { continue }
    if ($documented.Contains($name)) { continue }
    $covered = $false
    foreach ($prefix in $wildcardPrefixes) {
        if ($name.StartsWith($prefix)) { $covered = $true; break }
    }
    if (-not $covered) { $missing += $name }
}

Write-Host "Source environment names: $($sourceNames.Count)"
Write-Host "Documented environment names: $($documented.Count)"
if ($missing.Count -eq 0) {
    Write-Host "[PASS] Every runtime environment variable name in source is documented."
    exit 0
}

Write-Host "[FAIL] Undocumented environment variable names:" -ForegroundColor Red
foreach ($name in $missing) {
    Write-Host "  - $name" -ForegroundColor Red
}
exit 1
