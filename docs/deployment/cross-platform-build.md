# TM Trading Rust - Cross-Platform Build & Packaging Guide (Windows, Linux, macOS)

> Status: Updated for the native GPUI desktop migration (2026-12-22).<br>
> Authority: [`docs/TM-TRADING-RUST-MASTER-ROADMAP.md`](../TM-TRADING-RUST-MASTER-ROADMAP.md)

---

## 1. Overview & Multi-Platform Support Matrix

The TM Trading Rust codebase is designed for high-performance, cross-platform compilation. Every component compiles cleanly with standard Rust (`cargo`):

| Component | Target Binary | Windows (x64) | Linux (x64 / aarch64) | macOS (Intel / Apple Silicon) |
| :--- | :--- | :---: | :---: | :---: |
| **Desktop Control Center** | `tm-trading-desktop` | GPUI native (Direct3D) | GPUI native (X11/Wayland) | GPUI native (Metal/Cocoa) |
| **Management API Server** | `tm-trading-management-api` | Win32 Sockets | Linux epoll | macOS kqueue |
| **Supervised Host Agent** | `tm-trading-agent` | Job Object | Process Groups | Process Groups |
| **Market Worker** | `tm-trading-market-worker` | Native | Native | Native |
| **News Worker** | `tm-trading-news-worker` | Native | Native | Native |
| **AI Worker** | `tm-trading-ai-worker` | Native | Native | Native |
| **Notification Worker** | `tm-trading-notification-worker` | Native | Native | Native |
| **Research Worker** | `tm-trading-research-worker` | Native | Native | Native |

---

## 2. One-Click Packaging Scripts

The repository includes universal build and packaging automation scripts in the [`scripts/`](../../scripts) directory:

### On Linux or macOS (Bash)
```bash
# Make script executable (first time):
chmod +x ./scripts/package.sh

# Run compilation and packaging:
./scripts/package.sh

# Skip build if binaries are already compiled:
./scripts/package.sh --skip-build
```

### On Windows (PowerShell)
```powershell
# In Windows PowerShell or PowerShell 7+:
.\scripts\package.ps1

# Or skip build if already compiled:
.\scripts\package.ps1 -SkipBuild
```

The script automatically detects the host OS and architecture, compiles release binaries, stages configuration templates, creates an archive (`.zip` on Windows, `.tar.gz` on Linux/macOS), and calculates the SHA-256 integrity checksum into `dist/`.

---

## 3. Platform-Specific Prerequisites

### A. Windows (x86_64)
1. **Rust Toolchain**: `x86_64-pc-windows-msvc` (Visual Studio C++ Build Tools or Community Edition).
2. **Desktop runtime**: No WebView2 runtime or browser engine is required; the desktop renders natively with GPUI.
3. **Build Command**:
   ```powershell
   cargo build --workspace --release
   ```
   Binaries are produced in `target\release\*.exe`.

---

### B. Linux (Ubuntu / Debian / Fedora / Arch)
The GPUI desktop renders natively on X11 or Wayland. WebKitGTK is no longer required. Install a C toolchain, `pkg-config`, OpenSSL development headers, and the standard X11/Wayland, fontconfig, and xkbcommon development packages for your distribution.

#### 1. Install System Dependencies:
- **Ubuntu / Debian / Linux Mint**:
  ```bash
  sudo apt-get update
  sudo apt-get install -y build-essential pkg-config libssl-dev libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libxcb1-dev libwayland-dev
  ```
- **Fedora / RHEL**:
  ```bash
  sudo dnf install -y gcc gcc-c++ pkgconf-pkg-config openssl-devel fontconfig-devel libxkbcommon-devel libX11-devel libxcb-devel wayland-devel
  ```
- **Arch Linux / Manjaro**:
  ```bash
  sudo pacman -S base-devel pkgconf openssl fontconfig libxkbcommon libx11 libxcb wayland
  ```

A graphical session (X11 or Wayland) is required to run the desktop binary; the API, Agent, and workers run headlessly.

#### 2. Build:
```bash
cargo build --workspace --release
```
Binaries are produced in `target/release/` (e.g. `tm-trading-desktop`, `tm-trading-management-api`).

---

### C. macOS (Apple Silicon M1/M2/M3/M4 & Intel x86_64)
The GPUI desktop renders natively through Metal/Cocoa; no web view framework or extra third-party libraries are required.

#### 1. Install Xcode Command Line Tools:
```bash
xcode-select --install
```

#### 2. Build Native Binary:
```bash
# Apple Silicon (aarch64-apple-darwin) or Intel (x86_64-apple-darwin):
cargo build --workspace --release
```

#### 3. Build Universal Binary (Optional, supporting both Intel & Apple Silicon):
```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --workspace --release --target aarch64-apple-darwin
cargo build --workspace --release --target x86_64-apple-darwin
lipo -create -output target/release/tm-trading-desktop \
  target/aarch64-apple-darwin/release/tm-trading-desktop \
  target/x86_64-apple-darwin/release/tm-trading-desktop
```

---

## 4. Output Executable Binaries Reference

All executables reside in `target/release/` (or `dist/tm-trading-<platform>/bin/`):

1. **`tm-trading-desktop`** (`.exe` on Windows): Native GPUI Desktop Control Center with bilingual EN/VI UI.
2. **`tm-trading-management-api`** (`.exe` on Windows): Loopback HTTP/REST management and metrics server.
3. **`tm-trading-agent`** (`.exe` on Windows): Supervisor host agent managing worker life-cycles.
4. **`tm-trading-market-worker`** (`.exe` on Windows): Closed public bar ingestion worker.
5. **`tm-trading-news-worker`** (`.exe` on Windows): Rights-safe news feed worker.
6. **`tm-trading-ai-worker`** (`.exe` on Windows): Multi-provider AI reasoning & briefing worker.
7. **`tm-trading-notification-worker`** (`.exe` on Windows): Multichannel Telegram & audit worker.
8. **`tm-trading-research-worker`** (`.exe` on Windows): VSA & technical indicator scanning worker.
9. **`tm-trading-sample-worker`** (`.exe` on Windows): Reference IPC protocol worker.

---

## 5. `target/release/` vs `dist/` — What to Distribute

| Directory | Purpose |
| :--- | :--- |
| `target/release/` | Raw Cargo build output plus intermediate artifacts (`deps/`, `build/`, `incremental/`, `.pdb`, `.d`). Use only when developing or running locally via `.\scripts\start-all-services.ps1`. |
| `dist/` | Complete, redistributable release package produced by `.\scripts\package.ps1` (Windows) or `./scripts/package.sh` (Linux/macOS), including binaries, launcher scripts, `.env.example`, archive, and `.sha256` checksum. |

### Files to Ship
- **Full stack bundle (recommended for new machines):** `dist/tm-trading-<platform>-v<version>.zip` (or `.tar.gz`) plus its `.sha256` file, containing:
  - `bin/` — all 9 release executables listed above;
  - `scripts/` — `.ps1` / `.sh` lifecycle scripts and `scripts/lib/`;
  - Windows launchers: `start-all-services.cmd`, `stop-all-services.cmd`, `status-services.cmd`, `start-desktop-only.cmd`, `doctor.cmd`;
  - `.env.example` (copy to `.env` on the target host — never ship a `.env` containing real secrets), `README.txt`, `data/`, and `logs/`.
- **Desktop-only bundle (when the API already runs elsewhere):** `dist/tm-trading-desktop-<platform>-v<version>.zip` generated by `.\scripts\package-desktop-windows.ps1`.

Always re-run `.\scripts\package.ps1` (or `./scripts/package.sh`) after rebuilding release binaries so `dist/` stays in sync with `target/release/`.

---

## 6. Automated Version Bumping & GitHub Releases

### Version Bump Script (`scripts/bump-version.ps1`)
Every crate in the workspace inherits `version.workspace = true` from `Cargo.toml`. Use [`scripts/bump-version.ps1`](../../scripts/bump-version.ps1) to bump the version, update `Cargo.lock`, commit, and create the release tag `vX.Y.Z`:

```powershell
# Preview only (no file or git changes):
.\scripts\bump-version.ps1 patch -DryRun

# Bump patch / minor / major / explicit version, commit, and tag:
.\scripts\bump-version.ps1 patch -Tag
.\scripts\bump-version.ps1 minor -Tag
.\scripts\bump-version.ps1 0.2.0 -Tag

# Commit, tag, and push to origin (triggers GitHub Release CI):
.\scripts\bump-version.ps1 patch -Tag -Push
```

### Multi-Platform Release Workflow (`.github/workflows/release.yml`)
Pushing a tag matching `v*.*.*` (or triggering `workflow_dispatch` manually) runs [`.github/workflows/release.yml`](../../.github/workflows/release.yml):
1. Builds and packages release archives in parallel for:
   - **`windows-x64`** (`windows-latest`) via `.\scripts\package.ps1` (`.zip` + `.sha256`);
   - **`linux-x64`** (`ubuntu-latest`, installing X11/Wayland/fontconfig/xkbcommon/OpenSSL headers) via `./scripts/package.sh` (`.tar.gz` + `.sha256`);
   - **`macos-arm64`** (`macos-latest`) via `./scripts/package.sh` (`.tar.gz` + `.sha256`).
2. Aggregates all platform archives and checksums in the `release` job and publishes a GitHub Release (`gh release create --generate-notes`, or `--clobber` when updating an existing tag).
