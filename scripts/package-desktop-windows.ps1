#Requires -Version 5.1
<#
.SYNOPSIS
    Windows x64 compatibility entry point for the TM Trading Rust packager.
.DESCRIPTION
    The canonical release packaging flow lives in scripts/package.ps1; it
    supports Windows, Linux, and macOS with one copy-based staging layout.
    This script is retained so existing callers keep a Windows-only entry
    point, but it delegates to scripts/package.ps1 so every archive is
    produced by a single implementation. Use scripts/package.ps1 directly
    for new work.
.PARAMETER SkipBuild
    Forwarded to scripts/package.ps1; skip cargo build --workspace --release
    if the release binaries are already freshly compiled.
#>

[CmdletBinding()]
param (
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$canonicalPackage = Join-Path $repoRoot "scripts\package.ps1"
if (-not (Test-Path $canonicalPackage)) {
    Write-Error "Canonical packaging entry point not found: $canonicalPackage"
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  TM Trading Rust - Windows Packaging (compatibility entry)" -ForegroundColor Cyan
Write-Host "  Delegating to the canonical scripts/package.ps1" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

if ($SkipBuild) {
    & $canonicalPackage -SkipBuild
} else {
    & $canonicalPackage
}
exit $LASTEXITCODE
