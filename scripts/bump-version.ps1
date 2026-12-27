#Requires -Version 5.1
<#
.SYNOPSIS
    Bumps the workspace version in Cargo.toml, updates Cargo.lock, and optionally
    creates a git commit and release tag (`vX.Y.Z`) to trigger the GitHub Release workflow.
.PARAMETER Bump
    `patch`, `minor`, `major`, or an explicit semver string like `0.2.0`.
.PARAMETER Commit
    Create a git commit (`chore(release): bump version to vX.Y.Z`) after updating files.
.PARAMETER Tag
    Create an annotated git tag (`vX.Y.Z`). Implies `-Commit`.
.PARAMETER Push
    Push the commit and tag to `origin` to trigger `.github/workflows/release.yml`.
    Requires `-Tag`.
.PARAMETER DryRun
    Show what would change without modifying any files or git state.
#>

[CmdletBinding()]
param (
    [Parameter(Position = 0)]
    [string]$Bump = "patch",

    [switch]$Commit,
    [switch]$Tag,
    [switch]$Push,
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"

if ($Push -and -not $Tag) {
    throw "-Push requires -Tag so a release tag is pushed to trigger CI."
}
if ($Tag) {
    $Commit = $true
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$cargoTomlPath = Join-Path $repoRoot "Cargo.toml"
$content = Get-Content -Path $cargoTomlPath -Raw

if ($content -notmatch '(?ms)(\[workspace\.package\].*?^version\s*=\s*")(\d+)\.(\d+)\.(\d+)(")') {
    throw "Could not find [workspace.package] version = `"X.Y.Z`" in $cargoTomlPath"
}

$major = [int]$matches[2]
$minor = [int]$matches[3]
$patch = [int]$matches[4]
$currentVersion = "$major.$minor.$patch"

$nextVersion = switch -Regex ($Bump.Trim()) {
    '^major$' { "$($major + 1).0.0" }
    '^minor$' { "$major.$($minor + 1).0" }
    '^patch$' { "$major.$minor.$($patch + 1)" }
    '^\d+\.\d+\.\d+$' { $Bump.Trim() }
    default { throw "Invalid bump value '$Bump'. Use patch, minor, major, or X.Y.Z." }
}

$tagName = "v$nextVersion"
Write-Host "Version bump: $currentVersion -> $nextVersion ($tagName)" -ForegroundColor Cyan

if ($DryRun) {
    Write-Host "[DRY RUN] No files or git state modified." -ForegroundColor Yellow
    exit 0
}

if ($currentVersion -eq $nextVersion) {
    throw "New version '$nextVersion' is identical to current version '$currentVersion'."
}

if ($Commit) {
    $dirty = git -C $repoRoot status --porcelain
    if ($dirty) {
        throw "Working tree has uncommitted changes. Commit or stash them before running with -Commit/-Tag."
    }
}

$updated = [regex]::Replace(
    $content,
    '(?ms)(\[workspace\.package\].*?^version\s*=\s*")(\d+\.\d+\.\d+)(")',
    "`${1}$nextVersion`${3}",
    1
)
[System.IO.File]::WriteAllText($cargoTomlPath, $updated, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Updated Cargo.toml -> $nextVersion" -ForegroundColor Green

Push-Location $repoRoot
try {
    cargo update --workspace --offline | Out-Null
    if ($LASTEXITCODE -ne 0) {
        cargo metadata --format-version 1 --no-deps | Out-Null
    }
    Write-Host "Updated Cargo.lock" -ForegroundColor Green

    if ($Commit) {
        git add Cargo.toml Cargo.lock
        git commit -m "chore(release): bump version to $tagName"
        Write-Host "Created commit for $tagName" -ForegroundColor Green
    }

    if ($Tag) {
        git tag -a $tagName -m "Release $tagName"
        Write-Host "Created tag $tagName" -ForegroundColor Green
    }

    if ($Push) {
        git push origin HEAD
        git push origin $tagName
        Write-Host "Pushed commit and tag $tagName to origin." -ForegroundColor Green
    } elseif ($Tag) {
        Write-Host "Next step to trigger GitHub Release:" -ForegroundColor Yellow
        Write-Host "  git push origin HEAD && git push origin $tagName"
    }
} finally {
    Pop-Location
}
