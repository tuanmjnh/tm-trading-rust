# TM Trading Rust — Local Windows Setup Guide

## 1. Prerequisites

To build and run TM Trading Rust on Windows 10/11 x64, ensure the following software is installed:

1. **Rust Toolchain**:
   - Install via [rustup.rs](https://rustup.rs) (`stable-x86_64-pc-windows-msvc`).
   - Rust 1.80+ or 1.82+ is recommended.
2. **Visual Studio C++ Build Tools (MSVC)**:
   - Visual Studio 2022 Community or Build Tools with "Desktop development with C++" workload installed.
   - Includes `cl.exe`, `link.exe`, and Windows SDK 10/11.
3. **MongoDB Community Server**:
   - MongoDB 7.0+ or 8.0+ running on `127.0.0.1:27017` (service or standalone).
   - Alternatively, Docker: `docker run -d -p 27017:27017 --name mongo-tm mongo:7.0`.
   - A standalone server cannot commit multi-document transactions, so the AI Worker accepts it only when `TM_STORAGE_ALLOW_INSECURE_DEV` is set; see `docs/operations/runbooks.md`.

---

## 2. Preventing MSVC Compiler Error D8050

On some Windows systems with complex PATH or temporary directory configurations, MSVC `cl.exe` can fail while compiling C dependencies (e.g. `aws-lc-sys`) with:
```
cl : Command line error D8050 : cannot execute '...\c1.dll': failed to get command line into debug records
```

### Remediation:
1. Ensure both `TMP` and `TEMP` point to standard local short paths without trailing slashes, such as `C:\Users\<user>\AppData\Local\Temp`.
2. `scripts/dev.ps1` automatically verifies and normalizes `$env:TMP` and `$env:TEMP` before invoking `cargo`.
3. If running `cargo` manually from PowerShell, run:
   ```powershell
   $env:TMP = [System.IO.Path]::GetTempPath().TrimEnd('\')
   $env:TEMP = $env:TMP
   ```

---

## 3. Quick Start (Development Mode)

### Step 1: Copy Environment Template
```powershell
Copy-Item .env.example .env
```
Ensure `TM_STORAGE_ALLOW_INSECURE_DEV=1` is set in `.env` for local unencrypted MongoDB.

### Step 2: Start Full Stack with Auto-Build
Run the unified PowerShell development launcher:
```powershell
.\scripts\dev.ps1
```

Options:
- `.\scripts\dev.ps1 -Watch`: Watches `apps/desktop` and rebuilds/restarts the desktop binary when source files change (`cargo-watch` is used when installed; otherwise the script's file watcher does this).
- `.\scripts\dev.ps1 -Locale en`: Starts UI in English (default is `vi`).
- `.\scripts\dev.ps1 -Clean`: Runs `cargo clean` before building.
- `.\scripts\dev.ps1 -SkipBuild`: Uses the binaries already in `target\debug`.
- `.\scripts\dev.ps1 -EnvFile C:\path\.env.local`: Loads a specific file instead of searching upward.
- `.\scripts\dev.ps1 -ApiUrl http://127.0.0.1:8791`: Overrides `TM_TRADING_API_URL` for this run only.
- `.\scripts\dev.ps1 -WithBackend:$false`: Starts only the Desktop, against an API that is already running.
- `.\scripts\dev.ps1 -AllowDegradedStart`: Starts the Desktop even when the readiness result is not healthy.
- `.\scripts\dev.ps1 -RecoverWorker market-worker`: Posts one restart operation and exits. Requires a running API.

`.\scripts\dev.ps1 -?` prints the full parameter list. The launcher loads `.env` through `scripts\lib\load-env.ps1`, so every value lives in the environment or `.env` — never in the script — and a missing required secret is reported by name only.

### Step 3: What Starts Automatically:
1. Loads and validates configuration (process environment first, then `.env`). A malformed file or a missing required name exits with code 78.
2. Pre-builds all workspace binaries (`api`, `agent`, `desktop`, and all 6 workers) and verifies each one exists in `target\debug`.
3. Starts `tm-trading-management-api.exe` on the bind address from configuration and waits until `GET /api/v1/health` answers `200`. A live process whose storage is not ready is reported as a failure, not a success.
4. Starts `tm-trading-agent.exe` with `--start all` to supervise the worker fleet, then waits for the service snapshots it reports.
5. Launches the native GPUI Desktop UI (`tm-trading-desktop.exe`).

The Host Agent checkpoint directory (`target\debug\data\agent`) is kept between runs. Nothing in `dev.ps1` deletes it; a worker that is blocked is recovered with `-RecoverWorker <service-instance-id>`. On exit the launcher stops only the processes it started, identified by their process IDs, and asks each to close on its own before any force is considered.

---

## 4. Production / Release Rebuild & Launch

Running `target\release\tm-trading-*.exe` processes lock their binaries on Windows. After pulling updates or changing API/Desktop code (for example, `1M` monthly candles or the `1000`-bar chart cap), always stop the stack before rebuilding:

```powershell
.\scripts\stop-all-services.ps1
cargo build --release -p tm-trading-management-api -p tm-trading-desktop
.\scripts\start-all-services.ps1
```

If rebuilding all services including Agent and workers:

```powershell
.\scripts\stop-all-services.ps1
cargo build --release --workspace
.\scripts\start-all-services.ps1
```

If running from the packaged distribution (`dist/tm-trading-windows-x64/`):
1. Double-click `start-all-services.cmd`.
2. This script:
   - Loads `.env`.
   - Starts Management API minimized in background.
   - Starts Host Agent with `--start all` in background.
   - Launches Desktop Control Center.

For day-to-day development with Cargo aliases:
- `cargo api` — runs `tm-trading-management-api`
- `cargo agent` — runs `tm-trading-agent`
- `cargo desktop` — runs `tm-trading-desktop`

---

## 5. Verification & Log Inspection

Log files are placed in `target\logs\` during development:
- `target\logs\api.log`: Management API requests and endpoints.
- `target\logs\agent.log`: Host Agent lifecycle events, worker spawn messages, and heartbeat status.

To verify service status:
1. Open the Desktop UI — the **Overview** screen's **Service Fleet** card lists the registered services with observed state, readiness, restart count, and action buttons. Other screens (Market, Signals, News, Briefings, Providers, Notifications, Diagnostics, Watchlists, Settings) are in the sidebar.
2. The desktop startup report is written to `<exe_dir>\data\desktop\startup.log` (override with `TM_TRADING_DESKTOP_DATA_DIR`); saved preferences live in `settings.json` under the OS app-config directory.
3. Or query the API directly:
   ```bash
   curl http://127.0.0.1:8787/api/v1/services
   ```
