# TM Trading Desktop (Windows x64) Deployment & Packaging Guide

> Status: Current as of the GPUI desktop migration (2026-12-22).<br>
> Authority: [`docs/TM-TRADING-RUST-MASTER-ROADMAP.md`](../TM-TRADING-RUST-MASTER-ROADMAP.md)

---

## 1. Architecture Overview

The TM Trading Desktop application (`tm-trading-desktop`) is a native Windows operator dashboard built with **GPUI 0.3** through **gpui-kit 1.1.0**. It renders directly with the operating system graphics stack and needs no embedded web view or WebView2 runtime. It communicates strictly over HTTP/JSON with the local **Management API** (`tm-trading-management-api`) bound to loopback (`127.0.0.1:8787`).

```text
+-----------------------------------------------------------------------------------+
|                        TM Trading Desktop (GPUI window)                          |
|   (Native GPUI 0.3 + gpui-kit 1.1.0 + Bento layout + bilingual EN/VI UI)          |
+-----------------------------------------------------------------------------------+
                                    |
                    REST / JSON (Loopback Bearer Auth)
                                    v
+-----------------------------------------------------------------------------------+
|                         Management API (127.0.0.1:8787)                          |
|         (Axum + memory/MongoDB stores + Health/Diagnostics/Backup API)           |
+-----------------------------------------------------------------------------------+
          |                                               |
  MongoDB durable stores                        Command Polling & Heartbeats
          v                                               v
+-----------------------------+                 +-----------------------------------+
|      Supervised Agent       |                 |     Specialized Micro-Workers     |
| (Job Object / Process-Wrap) | <=============> |  (Market, News, AI, Notification) |
+-----------------------------+                 +-----------------------------------+
```

### Core Security & Safety Boundaries
1. **Information-First & Read-Only**: The desktop interface provides market overview, signal feeds, news, AI analysis briefings, notification delivery metrics, and service control. It does not place live orders and does not collect broker trading credentials.
2. **Loopback Isolation**: The Management API binds exclusively to `127.0.0.1` and authenticates every request using capability-based bearer tokens (`trading.*`).
3. **Redacted Support & Secrets**: All diagnostics and support bundles strip and redact bot tokens, API keys, and user secrets.
4. **No Web Runtime**: The desktop does not load HTML, CSS, or JavaScript assets and does not require Microsoft Edge WebView2.

---

## 2. System Prerequisites

| Component | Minimum Requirement | Recommended |
| :--- | :--- | :--- |
| **Operating System** | Windows 10 (Build 1809+, 64-bit) | Windows 11 (64-bit) |
| **Graphics** | Direct3D 11 capable GPU / driver | Current GPU driver |
| **Architecture** | `x86_64` (AMD64) | `x86_64` |
| **Rust Toolchain** | Version pinned in `rust-toolchain.toml` | Same pinned toolchain |
| **C++ Toolchain** | Visual Studio C++ Build Tools (MSVC) | Visual Studio 2022 Community / Build Tools |
| **Memory** | 512 MB RAM | 2 GB RAM |
| **Disk Space** | 100 MB free space | 500 MB free space (for logs and data) |

WebView2 is **not** required. No runtime bootstrapper or registry check is needed.

---

## 3. Running Desktop UI in Development

You can run the entire system in a single command, or manually in separate terminals.

### 3.1. Unified 1-Click Dev Runner (`scripts/dev.ps1`)
The fastest way to develop: it loads `.env` through `scripts\lib\load-env.ps1`, builds the workspace binaries, starts `tm-trading-management-api` and waits for `GET /api/v1/health`, starts the Host Agent, waits for its service snapshots, then opens the Desktop UI:

```powershell
# Default: Starts API and Host Agent, then opens Desktop UI
.\scripts\dev.ps1

# With file watcher that rebuilds and restarts the Desktop on source changes:
.\scripts\dev.ps1 -Watch

# Choose initial language:
.\scripts\dev.ps1 -Locale en

# Use the binaries already in target\debug:
.\scripts\dev.ps1 -SkipBuild

# Desktop only, against an API that is already running:
.\scripts\dev.ps1 -WithBackend:$false
```

`.\scripts\dev.ps1 -?` lists every parameter. The runner hard-codes no token, database URI, or worker setting; those come from the process environment or `.env`, and a missing required name exits with code 78 without printing a value.

### 3.2. Manual Multi-Terminal Runner
If you prefer running components in isolated terminals:

```powershell
# Terminal 1: Start backend Management API
cargo run -p tm-trading-management-api

# Terminal 2: Run the Desktop UI
cargo run -p tm-trading-desktop
```

### 3.3. GPUI Desktop
`apps/desktop` uses GPUI 0.3 through `gpui-kit` 1.1.0 and renders natively without a web view. Rebuild and run with `cargo run -p tm-trading-desktop` after changes; GPUI has no web hot-reload server. `scripts/dev.ps1 -Watch` (and `scripts/dev.sh --watch`) rebuilds and restarts the desktop binary when `apps/desktop/src` changes; `cargo-watch` is optional and used when installed.

### 3.4. Architecture Note: Why API and UI are decoupled
The **Management API (`apps/management-api`)** and **Desktop UI (`apps/desktop`)** are intentionally separated into distinct crates:
1. **Safety & Separation of Privilege**: The desktop GUI runs as an unprivileged client view without direct database write handles or broker socket handles.
2. **Headless & Microservice Operation**: The Management API and Agent can run headlessly on a local daemon or server, while multiple desktop client instances or CLI tools can attach via loopback bearer authentication.
3. **Packaging Independence**: The desktop GUI binary (`tm-trading-desktop.exe`) can be rebuilt or updated independently without restarting long-running worker processes or disrupting background research ingest.

---

## 4. Automated Windows Packaging Tool

The project includes a canonical multi-platform release packager: [`scripts/package.ps1`](../../scripts/package.ps1) (PowerShell on Windows, Linux, and macOS). Windows callers that used the legacy name can still invoke [`scripts/package-desktop-windows.ps1`](../../scripts/package-desktop-windows.ps1), which delegates to `scripts/package.ps1`; new work should call the canonical entry point directly.

### Running the Packager

```powershell
# From repository root in PowerShell:
.\scripts\package.ps1
```

To skip re-compiling if release binaries are already built:
```powershell
.\scripts\package.ps1 -SkipBuild
```

On Linux/macOS the POSIX twin `scripts/package.sh` produces the same layout (`.tar.gz` instead of `.zip`).

### Packaging Outputs
The packaging script produces:
1. Staging directory: `dist/tm-trading-windows-x64/`
   - `bin/`: All compiled release executables (`tm-trading-desktop.exe`, `tm-trading-management-api.exe`, `tm-trading-agent.exe`, and every worker). A missing release binary fails the package; the archive is never produced with a partial binary set.
   - `data/agent/`: Host Agent state directory.
   - `logs/`: Runtime logs written by the launchers.
   - `scripts/`: The same launcher and library scripts the repository runs — nothing is generated inline at package time.
   - `.env.example`: Canonical configuration template, copied verbatim.
   - `README.txt`: Layout, prerequisites, launcher table, exit-code 78 convention, and the read-only product boundary.
   - `start-all-services.cmd` / `start-desktop-only.cmd` / `status-services.cmd` / `stop-all-services.cmd` / `doctor.cmd`: Windows wrappers at the package root; POSIX users run the `.sh` launchers under `scripts/`.
2. Distribution zip: `dist/tm-trading-windows-x64-v0.1.0.zip`
3. Integrity checksum: `dist/tm-trading-windows-x64-v0.1.0.zip.sha256`

---

## 5. Configuration & Environment Variables

| Variable | Default Value | Description |
| :--- | :--- | :--- |
| `TM_TRADING_API_URL` | `http://127.0.0.1:8787` | Management API server endpoint |
| `TM_TRADING_LOCAL_API_TOKEN` | unset (required by API) | User bearer token for local API access (`trading.*` capabilities) |
| `TM_TRADING_LOCALE` | `en` | Initial UI locale (`en` for English, `vi` for Vietnamese). Overrides the saved language at startup. |
| `TM_TRADING_DESKTOP_DATA_DIR` | `<exe_dir>\data\desktop` | Directory for the desktop `startup.log` report |
| `TM_TRADING_MARKET_SYMBOLS` | unset (defaults to `BTCUSDT,ETHUSDT,SOLUSDT`) | Fallback symbols used by Market views when no watchlist is stored |
| `TM_LOG_FORMAT` | `compact` | Logging format (`compact` or `json`) |

Desktop preferences (theme mode, visual style, accent color, language, sidebar mode, API URL fallback, window placement) are stored in `settings.json` under the OS application-config directory resolved through `directories` (on Windows: `%APPDATA%\TM\TM Trading Desktop\config\settings.json`). Changes in the Settings screen save immediately. `TM_TRADING_LOCALE`, `TM_TRADING_API_URL`, and `TM_TRADING_MARKET_SYMBOLS` from the process environment or `.env` take precedence at startup.

---

## 6. Operations & Health Verification

Once launched, verify system health using the built-in screens:
1. **Status bar**: shows the last refresh time, connection state (`Connected` / `Disconnected`), service readiness ratio, and the configured API URL. The titlebar has refresh, notifications, and settings actions.
2. **Overview**: service fleet table with Start/Stop/Restart and Clear Retry Block, market pulse, watchlist, and dashboard summary. Destructive or state-changing actions open a confirmation dialog.
3. **Notifications**: outbox queue, delivery audit logs, and the Send Test Notification dialog.
4. **Diagnostics**:
   - Management API version, OS, CPU architecture, and server uptime.
   - Storage kind (`memory` or `mongodb`) and database name.
   - Worker heartbeat snapshots and notification queue statistics.
5. **Export Support Bundle**: click **Generate Support Bundle** in Diagnostics and confirm to inspect or copy a redacted diagnostic snapshot.
6. **Settings**: switch theme mode (System / Light / Dark), visual style, accent color, language (EN/VI), and sidebar mode (Expanded / Rail / Hidden).

---

## 7. Troubleshooting Common Issues

### Issue 1: Configuration error banner on startup
- **Symptom**: The window opens with a configuration error banner and/or a toast, or `.env` diagnostics appear in the log.
- **Fix**: The error names variables and line numbers only. Check `.env` syntax and required values, then restart the app. The startup report is written to `<exe_dir>\data\desktop\startup.log` (or `TM_TRADING_DESKTOP_DATA_DIR\startup.log`). Delete the app-config `settings.json` to reset saved desktop preferences.

### Issue 2: "Disconnected: connection refused"
- **Symptom**: The status bar shows disconnected state and screens show error banners with empty states.
- **Fix**: Ensure the Management API is running (`start-all-services.cmd` or `cargo run -p tm-trading-management-api`). Check that port `8787` is not blocked or occupied, and that `TM_TRADING_API_URL` and `TM_TRADING_LOCAL_API_TOKEN` match the API configuration.

### Issue 3: Screens stay empty while the API is offline
- **Symptom**: A list screen shows an error banner and an empty state instead of loading forever.
- **Fix**: This is expected. Restore the API; the desktop polls again within a few seconds and repopulates the screens.

### Issue 4: Backup verification failed (SHA-256 mismatch)
- **Symptom**: Attempting to restore a configuration backup returns `400 Bad Request`.
- **Fix**: The backup JSON payload was altered or truncated. Re-export the archive from the source system or verify using `POST /api/v1/system/backup/verify`.
