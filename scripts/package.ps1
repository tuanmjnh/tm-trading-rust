#Requires -Version 5.1
<#
.SYNOPSIS
    Universal Multi-Platform Packaging Tool for TM Trading Rust.
    Supports Windows (PowerShell 5.1/7+), Linux (pwsh), and macOS (pwsh).
.DESCRIPTION
    Builds workspace release binaries with cargo, collects executables,
    configuration templates, and launch scripts, packages them into an
    optimized archive (.zip on Windows, .tar.gz on Linux/macOS), and calculates
    the SHA-256 integrity checksum.
.PARAMETER SkipBuild
    Skip cargo build --workspace --release if binaries are already freshly compiled.
#>

[CmdletBinding()]
param (
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $repoRoot

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  TM Trading Rust - Universal Multi-Platform Packager" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# 1. Detect Operating System and Architecture
$targetIsWin = $false
$targetIsMac = $false

if ($PSVersionTable.PSEdition -eq "Core") {
    $targetIsWin = $IsWindows
    $targetIsMac = $IsMacOS
} else {
    $targetIsWin = ([System.Environment]::OSVersion.Platform -eq [System.PlatformID]::Win32NT)
}

$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLower()
$archNormalized = switch ($arch) {
    "x64" { "x64" }
    "arm64" { "arm64" }
    default { $arch }
}

if ($targetIsWin) {
    $platform = "windows-$archNormalized"
    $exeExt = ".exe"
    $archiveExt = "zip"
} elseif ($targetIsMac) {
    $platform = "macos-$archNormalized"
    $exeExt = ""
    $archiveExt = "tar.gz"
} else {
    $platform = "linux-$archNormalized"
    $exeExt = ""
    $archiveExt = "tar.gz"
}

Write-Host "  Detected Platform: $platform" -ForegroundColor Green

# 2. Extract version from Cargo.toml
$cargoToml = Get-Content (Join-Path $repoRoot "Cargo.toml") -Raw
if ($cargoToml -match '\[workspace\.package\][\s\S]*?version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    $version = "0.1.0"
}
Write-Host "  Target Release Version: v$version" -ForegroundColor Green

# 3. Compile release binaries if requested
if (-not $SkipBuild) {
    Write-Host "[1/5] Compiling release binaries (cargo build --workspace --release)..." -ForegroundColor Yellow
    cargo build --workspace --release
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Cargo build failed with exit code $LASTEXITCODE."
    }
} else {
    Write-Host "[1/5] Skipping build step (-SkipBuild specified)..." -ForegroundColor Yellow
}

# 4. Setup staging directory
$distDir = Join-Path $repoRoot "dist"
$stageDir = Join-Path $distDir "tm-trading-$platform"
$archiveName = "tm-trading-$platform-v$version.$archiveExt"
$archivePath = Join-Path $distDir $archiveName
$shaPath = Join-Path $distDir "$archiveName.sha256"

if (Test-Path $stageDir) {
    Remove-Item -Recurse -Force $stageDir
}
New-Item -ItemType Directory -Force (Join-Path $stageDir "bin") | Out-Null
New-Item -ItemType Directory -Force (Join-Path $stageDir (Join-Path "data" "agent")) | Out-Null
New-Item -ItemType Directory -Force (Join-Path $stageDir "logs") | Out-Null
New-Item -ItemType Directory -Force (Join-Path (Join-Path $stageDir "scripts") "lib") | Out-Null

# 5. Collect executables
Write-Host "[2/5] Collecting release binaries..." -ForegroundColor Yellow
$binaries = @(
    "tm-trading-desktop",
    "tm-trading-management-api",
    "tm-trading-agent",
    "tm-trading-market-worker",
    "tm-trading-news-worker",
    "tm-trading-ai-worker",
    "tm-trading-notification-worker",
    "tm-trading-research-worker",
    "tm-trading-sample-worker"
)

$targetRelease = Join-Path $repoRoot "target\release"
foreach ($bin in $binaries) {
    $binFile = "$bin$exeExt"
    $src = Join-Path $targetRelease $binFile
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination (Join-Path $stageDir "bin") -Force
        Write-Host "  + Included: $binFile" -ForegroundColor Gray
    } else {
        Write-Error "Required binary missing from release folder: $binFile"
        exit 1
    }
}

# 6. Add configuration template & launch scripts
Write-Host "[3/5] Adding launch scripts and configuration templates..." -ForegroundColor Yellow

$canonicalEnvExample = Join-Path $repoRoot ".env.example"
if (-not (Test-Path $canonicalEnvExample)) {
    Write-Error "Canonical configuration template not found: $canonicalEnvExample"
    exit 1
}
Copy-Item -Path $canonicalEnvExample -Destination (Join-Path $stageDir ".env.example") -Force
Write-Host "  + Copied canonical .env.example" -ForegroundColor Gray

$readmeTxt = @"
========================================================================
  TM Trading Desktop Control Center & Services ($platform)
  Version: v$version
========================================================================

SYSTEM PREREQUISITES:
  - Windows: Windows 10/11 x64 (GPUI native renderer; no WebView2 required).
  - Linux: webkit2gtk-4.1 / gtk3 packages installed.
  - macOS: macOS 11+ (Big Sur or newer).

INSTALLED LAYOUT:
  bin/                  All release executables (desktop, management API,
                        agent, and every worker).
  data/agent/           Host Agent state directory.
  logs/                 Runtime logs written by the launchers.
  scripts/              The same launcher and library scripts the repository
                        runs; nothing is generated inline at package time.
  .env.example          Canonical configuration template, copied verbatim.

QUICK START:
  1. Copy '.env.example' to '.env' and set the required local tokens named in
     it. Values are never shipped with the release.
  2. Run 'start-all-services.cmd' (Linux/macOS: './start-all-services.sh') to
     launch the Management API, Host Agent, workers, and Desktop Control
     Center. Readiness is verified via the API health endpoint before the
     desktop opens.
  3. Or run 'start-desktop-only.cmd' to connect to an existing server.
  4. Inspect and stop the installation with 'status-services.cmd' and
     'stop-all-services.cmd'; 'doctor.cmd' runs a read-only health audit.

LAUNCHER SCRIPTS (root of the package):
  start-all-services   Start Management API, agent, workers, and desktop.
  start-desktop-only   Start only the Desktop Control Center.
  status-services      Show desired, observed, and readiness state per service.
  stop-all-services    Gracefully stop the PIDs this installation started.
  doctor               Read-only health audit of the installation.
  Windows users run the matching '.cmd' wrappers; POSIX users run the '.sh'
  launchers under scripts/.

EXIT CODES:
  78   Configuration error: a required value is missing or invalid. Fix .env
       and re-run; the services are not started on a configuration failure.
  0    Success.

SECURITY NOTICE:
  - This system is strictly read-only and information-first.
  - Live order execution and broker credentials storage are intentionally omitted.
  - Management API binds strictly to loopback (127.0.0.1).
  - Shutdown is scoped to the PIDs recorded in data/pids.json for this
    installation; it never force-kills unrelated tm-trading processes.
========================================================================
"@
Set-Content -Path (Join-Path $stageDir "README.txt") -Value $readmeTxt -Encoding UTF8

$canonicalScripts = Join-Path $repoRoot "scripts"
if (-not (Test-Path (Join-Path $canonicalScripts "lib\load-env.ps1"))) {
    Write-Error "Canonical script library not found under $canonicalScripts"
    exit 1
}

# The packaged launcher is the same file the repository runs. Copying instead of
# generating inline keeps one implementation of startup order, health waiting, and
# PID-scoped shutdown for both the source tree and the released package.
$libFiles = @("load-env.ps1", "load-env.sh", "runtime.ps1", "runtime.sh", "preflight.ps1", "preflight.sh")
foreach ($lib in $libFiles) {
    $src = Join-Path $canonicalScripts (Join-Path "lib" $lib)
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination (Join-Path $stageDir "scripts\lib") -Force
        Write-Host "  + Copied scripts/lib/$lib" -ForegroundColor Gray
    }
}

$launcherFiles = @(
    "start-all-services.ps1",
    "start-desktop-only.ps1",
    "stop-all-services.ps1",
    "status-services.ps1",
    "doctor.ps1",
    "dev.ps1",
    "start-all-services.sh",
    "start-desktop-only.sh",
    "stop-all-services.sh",
    "status-services.sh",
    "doctor.sh",
    "dev.sh"
)
foreach ($launcher in $launcherFiles) {
    $src = Join-Path $canonicalScripts $launcher
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination (Join-Path $stageDir "scripts") -Force
        Write-Host "  + Copied scripts/$launcher" -ForegroundColor Gray
    }
}

if ($targetIsWin) {
    foreach ($wrapper in @("start-all-services.cmd", "start-desktop-only.cmd", "stop-all-services.cmd", "status-services.cmd", "doctor.cmd")) {
        $src = Join-Path $canonicalScripts $wrapper
        if (Test-Path $src) {
            Copy-Item -Path $src -Destination $stageDir -Force
            Write-Host "  + Copied $wrapper" -ForegroundColor Gray
        }
    }
} else {
    foreach ($sh in @("start-all-services.sh", "start-desktop-only.sh", "stop-all-services.sh", "status-services.sh", "doctor.sh", "dev.sh")) {
        $path = Join-Path $stageDir (Join-Path "scripts" $sh)
        if (Test-Path $path) {
            chmod +x $path
        }
    }
}

# 7. Create Archive and Calculate SHA-256
Write-Host "[4/5] Creating distribution archive ($archiveName)..." -ForegroundColor Yellow
if (Test-Path $archivePath) {
    Remove-Item -Force $archivePath
}

if ($archiveExt -eq "zip") {
    Compress-Archive -Path "$stageDir\*" -DestinationPath $archivePath -CompressionLevel Optimal
} else {
    tar -czf $archivePath -C $distDir "tm-trading-$platform"
}

Write-Host "[5/5] Calculating SHA-256 checksum..." -ForegroundColor Yellow
$hash = (Get-FileHash -Path $archivePath -Algorithm SHA256).Hash
Set-Content -Path $shaPath -Value "$hash  $archiveName" -Encoding ASCII

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  Packaging Complete!" -ForegroundColor Green
Write-Host "  Platform: $platform" -ForegroundColor White
Write-Host "  Archive:  $archivePath" -ForegroundColor White
Write-Host "  SHA-256:  $hash" -ForegroundColor White
Write-Host "  Checksum: $shaPath" -ForegroundColor White
Write-Host "==========================================================" -ForegroundColor Cyan
