# TM Trading Rust

A Rust-first, API-first, Desktop-first market-intelligence and service-management platform.

The authoritative product and architecture specification is [`docs/TM-TRADING-RUST-MASTER-ROADMAP.md`](docs/TM-TRADING-RUST-MASTER-ROADMAP.md).

## Current status

The implemented platform now includes the Axum Management API, typed API client, GPUI Desktop control center, Market Overview/Market Pulse panels, visible Watchlist, Signal Center, News & Events, and AI Briefing tables with detail Slideovers and EN/VI localization, independent Host Agent, opt-in Market, Research, News, AI, and Notification workers, MongoDB-backed durable operations, provider configuration, owner-scoped watchlists and research-event reads, the deterministic TA/indicator/VSA research engine, the legacy-compatible news source registry and news item store, the RSS/Atom feed adapter with the opt-in News Worker, the AI provider/model/task-route registries with honest model-discovery (`UNSUPPORTED`) and quota (`UNKNOWN`) capability states, evidence-bound AI briefing storage and owner-scoped reads, the durable owner-scoped AI job queue, and the Notification Center panel backed by the durable outbox and audit logs.

The P0-P5 stabilization work added canonical `.env` loading, a deterministic `scripts/dev.ps1`, one canonical Windows package flow, `scripts/doctor.ps1`, the `clear_retry_block` operator action, repository-backed Dashboard Summary aggregates with per-section `ok/empty/partial/stale/error` status, the native GPUI desktop control center with sidebar navigation, focused screens, an Overview dashboard, light/dark/system themes, and confirmation dialogs, the `cookie` 0.18.4 security update, and the dependency audit record. Implemented code is not the same as runtime-verified behavior: see [`docs/audits/dependency-audit-2026-12-16.md`](docs/audits/dependency-audit-2026-12-16.md) and the final P7 report for what was actually executed versus blocked by missing credentials or external services.

## Quick start

1. Copy `.env.example` to `.env` and set local MongoDB and local tokens (never commit secrets).
2. Run `.\scripts\doctor.ps1` for a read-only preflight.
3. Run `.\scripts\dev.ps1` for development, or build the release package with `.\scripts\package.ps1`, extract it, configure `.env`, and double-click `start-all-services.cmd`. Use `stop-all-services.cmd` and `status-services.cmd` for the packaged lifecycle.

Phase 7's core news and AI briefing deliverables are implemented, including dedicated Anthropic Messages and Gemini `generateContent` adapters; OpenAI and OpenRouter currently use the OpenAI-compatible adapter. Model discovery and quota endpoints are not implemented by any adapter, so provider profiles report `model_discovery = UNSUPPORTED` and `quota_state = UNKNOWN`. Phase 8 delivers the complete multichannel notification system: domain models, durable outbox queue and audit logs, Telegram transport client, supervised notification worker, Management API endpoints, and Desktop Notification Center panel. Phase 9 completes the local desktop release hardening: secret-redacted system diagnostics, support bundle export, GPUI native desktop packaging, configuration backup/restore with SHA-256 integrity verification, automated release packager (`scripts/package.ps1`), and detailed operational runbooks. The project continues to reuse the existing MongoDB data where practical and does not perform a destructive migration.

## Product boundary

TM Trading Rust is information-first and read-only. It observes public market data, preserves research evidence, produces read-only research events and summaries, and manages supporting services.

It does **not** provide:

- live or demo order placement, amendment, or cancellation;
- private exchange or broker credentials;
- balances, positions, order tickets, or portfolio execution;
- autonomous or AI-driven trading;
- a second user, role, or application registry.

TM Hub remains authoritative for identity, sessions, RBAC, routes, and shared configuration.

## Prerequisites

- Rust stable toolchain (the repository pins the supported version in `rust-toolchain.toml`)
- Node.js and pnpm only when running or comparing the legacy source project
- MongoDB when testing against existing data; unit tests do not require it
- Windows 10/11 x64 for the first Desktop release

## Workspace commands

The required verification commands are:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

Regenerate and verify the API contract snapshot with:

```powershell
cargo run -p tm-trading-contracts --example generate_openapi
git diff --exit-code -- docs/api/openapi.yaml
```

The CI workflow also runs a RustSec dependency audit and a repository secret scan with pinned third-party actions.

### Running the Desktop UI in Development

You can run the entire system (Backend API + Desktop UI) in a **single command**, or run them separately:

#### Option A: 1-Click Unified Runner (Recommended)
Loads the repository `.env` through the canonical loader, builds the workspace binaries, starts the Management API, waits for `GET /api/v1/health`, starts the Host Agent, waits for service snapshots, then launches the Desktop UI:

```powershell
# Windows (PowerShell) - Single command to start API, Host Agent & UI:
.\scripts\dev.ps1

# With Auto-Reload / File Watcher enabled:
.\scripts\dev.ps1 -Watch

# Switch language to English:
.\scripts\dev.ps1 -Locale en

# Reuse the binaries already in target\debug:
.\scripts\dev.ps1 -SkipBuild

# Start only the Desktop against an API that is already running:
.\scripts\dev.ps1 -WithBackend:$false

# Post a restart operation for one stalled service and exit:
.\scripts\dev.ps1 -RecoverWorker market-worker
```

`.\scripts\dev.ps1 -?` lists every parameter. No token, database URI, or worker setting is hard-coded in the launcher: values come from the process environment first, then `.env`, and the launcher never prints a secret.

On Linux / macOS the same flags are spelled with `--`:
```bash
./scripts/dev.sh                 # full stack
./scripts/dev.sh --watch         # rebuild the Desktop on source changes
./scripts/dev.sh --locale en
./scripts/dev.sh --skip-build
./scripts/dev.sh --desktop-only
./scripts/dev.sh --recover-worker market-worker
./scripts/dev.sh --help
```

#### Option B: Manual Multi-Terminal Runner
If you prefer running components in isolated terminals:

```powershell
# Terminal 1: Run the Management API backend on loopback (port 8787)
cargo api        # alias for: cargo run -p tm-trading-management-api

# Terminal 2: Launch the Desktop UI
cargo desktop    # alias for: cargo run -p tm-trading-desktop

# Optional: Run the Host Agent directly
cargo agent      # alias for: cargo run -p tm-trading-agent
```

Because this repository is a Cargo virtual workspace with 9 binaries, bare `cargo run` cannot pick a default target (and Cargo does not allow overriding built-in `cargo run` with an alias). Use `.\scripts\dev.ps1` to start the full stack in one command, or use the shortcuts in `.cargo/config.toml` above.

#### Desktop local stack controls & preferences
In **Settings (`Ctrl+0`) → Local stack** (enabled only when `TM_TRADING_API_URL` targets a loopback address such as `127.0.0.1`, `localhost`, or `::1`), you can configure:
- **Auto-start API & services on launch** (`auto_start_backend`, default `false`): automatically invokes `scripts/start-all-services.ps1 -NoDesktop` (or `.sh --no-desktop`) once when the API is unreachable at startup.
- **Hide console window (CMD)** (`hide_console`, default `true`): runs local start/stop scripts hidden with `CREATE_NO_WINDOW` and `-WindowStyle Hidden` on Windows; turn off to inspect live script output.
- **PowerShell** (`powershell_mode`, default `auto`): mirrors `tm-system-manager` — `Auto` prefers PowerShell 7 (`pwsh.exe`) for UTF-8 and falls back to Windows PowerShell 5.1 (`powershell.exe`); you can also pin `PowerShell 7` or `Windows PowerShell 5.1`.
- **Start / Stop API & services** buttons for the local stack (stopping always asks for confirmation). Individual workers continue to be managed from the Overview **Service Fleet** table.

#### Desktop UI technology (GPUI)
`apps/desktop` uses GPUI 0.3 through `gpui-kit` 1.1.0. It renders natively without a web view and requires no WebView2 runtime. Re-run `cargo run -p tm-trading-desktop` after changes; GPUI has no hot-reload server. `scripts/dev.ps1 -Watch` (or `scripts/dev.sh --watch`) rebuilds and restarts the desktop binary when `apps/desktop/src` changes.

#### Option D: Workspace Cleanup & Disk Optimization
Cargo build caches can accumulate gigabytes of debug symbols and intermediate objects over time. You can clean up with:
```powershell
# Quick clean of target/ and temporary logs:
.\scripts\clean.ps1

# Full clean including dist/ release bundles:
.\scripts\clean.ps1 -Full

# Or clean before dev run:
.\scripts\dev.ps1 -Clean
```
*Note: The project's root `Cargo.toml` is configured with `[profile.dev.package."*"] debug = 0` to prevent multi-gigabyte PDB debug symbol bloat from third-party dependencies while preserving full debuginfo for workspace crates.*

#### Environment Variables for Desktop Development:
- `TM_TRADING_API_URL`: Backend API URL (default: `http://127.0.0.1:8787`).
- `TM_TRADING_LOCAL_API_TOKEN`: Local operator bearer token for authenticated commands.
- `TM_TRADING_LOCALE`: UI language (`en` for English, `vi` for Vietnamese, default: `en`).
- `TM_DATABASE_URI`: MongoDB connection URI (default in dev scripts: `mongodb://127.0.0.1:27017`).
- `TM_DATABASE_NAME`: Database name (default: `tm-trading-rust`).
- `TM_STORAGE_ALLOW_INSECURE_DEV`: Set to `1` or `true` in local development to permit non-TLS MongoDB connections and activate automatic dev fallback configurations.
- `TM_TRADING_DESKTOP_DATA_DIR`: Custom data directory for the desktop `startup.log` report (default `<exe_dir>/data/desktop`).
- `TM_TRADING_MARKET_SYMBOLS`: Fallback comma-separated symbols used by Market views when no watchlist is stored.

Desktop settings (theme, style, accent, language, sidebar mode, auto-start backend, hide console window, PowerShell preference) are saved in `settings.json` under the OS app-config directory through `directories`; a `.env` or process value for `TM_TRADING_LOCALE`, `TM_TRADING_API_URL`, or `TM_TRADING_MARKET_SYMBOLS` overrides the saved value at startup.
- `RUST_LOG`: Log level filter (e.g. `info`, `debug`, `trace`).

```powershell
# Example: Launch Desktop UI with Vietnamese language and custom API endpoint
$env:TM_TRADING_LOCALE="vi"
$env:TM_TRADING_API_URL="http://127.0.0.1:8787"
cargo run -p tm-trading-desktop
```

Build and exercise the independent Agent/sample-worker runtime:

```powershell
cargo build -p tm-trading-agent -p tm-trading-sample-worker
$selfTestState = Join-Path (Resolve-Path target/tmp).Path ("agent-self-test-" + [guid]::NewGuid().ToString("N"))
.\target\debug\tm-trading-agent.exe --self-test --worker-dir .\target\debug --state-dir $selfTestState
$crashState = Join-Path (Resolve-Path target/tmp).Path ("agent-crash-test-" + [guid]::NewGuid().ToString("N"))
.\target\debug\tm-trading-agent.exe --crash-after-ms 100 --worker-dir .\target\debug --state-dir $crashState
```

The Agent holds an exclusive lock for its state directory and persists a small local process checkpoint there. Windows workers run in a kill-on-close Job Object; Unix workers run in a process group, with abrupt Unix descendant cleanup still requiring runtime verification. A second Agent using the same state directory fails closed.

No command is considered passed unless it was executed and its result observed. Reports use `PASS`, `FAIL`, `NOT RUN`, `BLOCKED`, or `SKIPPED`.

## Documentation

- [`docs/TM-TRADING-RUST-MASTER-ROADMAP.md`](docs/TM-TRADING-RUST-MASTER-ROADMAP.md) — product and architecture authority
- [`docs/architecture/system-architecture.md`](docs/architecture/system-architecture.md) — current implemented architecture and phase status
- [`docs/deployment/cross-platform-build.md`](docs/deployment/cross-platform-build.md) — multi-platform compilation guide (Windows, Linux, macOS)
- [`docs/deployment/desktop-windows.md`](docs/deployment/desktop-windows.md) — Windows Desktop release deployment and packaging guide
- [`docs/operations/service-catalog.md`](docs/operations/service-catalog.md) — registered worker definitions and readiness probes
- [`docs/operations/runbooks.md`](docs/operations/runbooks.md) — operational runbooks (diagnostics, support bundles, backup/restore, shutdown)
- [`docs/ai/providers-and-models.md`](docs/ai/providers-and-models.md) — AI provider profiles, adapter protocols, and models
- [`docs/migration/source-inventory.md`](docs/migration/source-inventory.md) — audited legacy source inventory
- [`docs/migration/module-mapping.md`](docs/migration/module-mapping.md) — source-to-target mapping
- [`docs/migration/data-contract-map.md`](docs/migration/data-contract-map.md) — MongoDB and event contract map
- [`docs/migration/tm-hub-integration-map.md`](docs/migration/tm-hub-integration-map.md) — TM Hub integration contract
- [`docs/desktop/unified-dashboard.md`](docs/desktop/unified-dashboard.md) — GPUI Desktop Control Center: shell layout, screens, overlays, theme, and data rules
- [`docs/configuration/overview.md`](docs/configuration/overview.md) — configuration precedence, ownership and environment forwarding
- [`docs/configuration/environment-variables.md`](docs/configuration/environment-variables.md) — exhaustive variable reference
- [`docs/configuration/local-windows-setup.md`](docs/configuration/local-windows-setup.md) — local Windows setup, startup, doctor and troubleshooting
- [`docs/operations/service-startup-troubleshooting.md`](docs/operations/service-startup-troubleshooting.md) — diagnosis tree for API, MongoDB, Agent, workers, AI and Telegram
- [`docs/audits/dependency-audit-2026-12-16.md`](docs/audits/dependency-audit-2026-12-16.md) — RustSec advisory remediation and transitive warning review
- [`docs/api/openapi.yaml`](docs/api/openapi.yaml) — generated API contract snapshot

## Development rules

See [`AGENTS.md`](AGENTS.md). The legacy repository at `D:\Applications\tm-trading` is a read-only migration reference during the port; it is not modified by this project.

## Build & Disk Optimization

`Cargo.toml` is configured to keep Rust build artifacts compact:

- `[profile.dev]` uses `debug = "line-tables-only"`.
- `[profile.dev.package."*"]` and `[profile.test.package."*"]` set `debug = 0`.
- `[profile.release]` sets `strip = "debuginfo"`.

Common commands:

```powershell
cargo check --workspace
cargo test --workspace
cargo clean
```
