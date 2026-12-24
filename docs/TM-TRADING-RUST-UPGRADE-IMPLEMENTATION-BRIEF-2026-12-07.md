# TM Trading Rust — System Stabilization, Truthful Data & Unified Dashboard Upgrade

> **Historical note (2026-12-22):** This brief records the P0–P7 plan and audit snapshot. The implemented desktop is now native GPUI 0.3 via `gpui-kit` 1.1.0 (no Dioxus, no WebView2) with sidebar navigation and focused screens. Dioxus/WebView2/source-file references below describe the audited baseline, not the current UI; see `docs/desktop/unified-dashboard.md`.
>
> **Document type:** Implementation brief / coding-agent execution order  
> **Repository:** `https://github.com/tuanmjnh/tm-trading-rust`  
> **Target branch:** `main` (create a dedicated feature branch before editing)  
> **Audit snapshot:** 2026-12-07  
> **Last observed `main` commit:** `c187a1b3bf4a2bab1ed7a26adbb4ce1f9cf730f8` (`feat: add Windows x64 desktop and services packaging script`, 2026-11-27)  
> **Primary platform:** Windows 10/11 x64 Desktop  
> **Technical stack to preserve:** Rust workspace, Dioxus Desktop 0.7, Axum Management API, Tokio Host Agent/Supervisor, independent worker processes, MongoDB repositories  
> **Product authority:** `docs/TM-TRADING-RUST-MASTER-ROADMAP.md` and the information-first/read-only product boundary described below.

---

## 0. Instructions to the coding agent

This is an execution task, not a request to write another audit and stop. Inspect the current checkout, implement the required changes in small vertical slices, run tests, update documentation, and report exactly what was and was not verified.

### 0.1 Required execution behavior

1. Read this brief, `AGENTS.md`, the full `docs/TM-TRADING-RUST-MASTER-ROADMAP.md`, current architecture docs, service catalog, runbooks, configuration docs, and the relevant source/tests before editing.
2. Verify the actual checked-out `HEAD`, branch, clean/dirty worktree, untracked files, and any local changes. Do not overwrite or discard user changes.
3. Work on a new feature branch from the current `main`. Do not force-push, rewrite history, or commit directly to `main` unless the owner has explicitly requested that.
4. Implement P0 and P1 before polishing UI or adding new product features. Do not start cloud deployment or new worker features while local Windows startup and real data flow are unreliable.
5. Preserve the existing Rust/Dioxus/Axum/Agent/worker architecture. Do not rewrite the application in Nuxt, Node, Electron, Tauri, or another stack.
6. Preserve existing MongoDB collections, document shapes, indexes, ownership semantics, event IDs, timestamps, leases, idempotency, and provenance. No destructive migration or broad collection reset.
7. Do not delete Agent checkpoints, MongoDB records, user watchlists, provider configurations, news sources, AI jobs, briefings, or notification history to make tests or startup pass.
8. Do not ship credentials, fixed bearer tokens, example API keys, or production secrets in source code, release archives, logs, process command lines, or screenshots.
9. Do not claim a build, test, Windows launch, provider call, MongoDB verification, Telegram delivery, or package smoke test passed unless it was actually run and its result observed.
10. Every verification item must be labelled `PASS`, `FAIL`, `NOT RUN`, `BLOCKED`, or `SKIPPED`, with evidence and reason.
11. The UI must never invent or synthesize market, research, news, AI, notification, or service metrics. Unknown values must be shown as unavailable/unknown, not as zero or fabricated current values.
12. Technical documentation, source comments, logs, identifiers, and tests remain in English as required by `AGENTS.md`. UI strings remain localized through the existing EN/VI localization layer.
13. Make coherent commits by phase. Each commit must include implementation, tests, and relevant docs; do not combine unrelated architecture rewrites.
14. Do not ask the owner routine design questions that this brief already resolves. When a credential, live account, external permission, production database, or paid resource is unavailable, implement safe local/test behavior and mark that external verification `BLOCKED`.

### 0.2 Product decisions that must remain unchanged

`tm-trading-rust` is a **market intelligence, signal research, and service-management application**. Its active product is information-first and read-only.

In scope:

- Public market-data observation and historical closed candles.
- Watchlists and market overview/pulse.
- Deterministic technical research and evidence-backed research events.
- News and event aggregation with source, publication time, and ingestion time.
- AI summaries/briefings grounded in stored market/research/news evidence.
- Informational alerts and Telegram delivery.
- Worker/service operations, health, logs, diagnostics, backup and restore.
- Local Windows Desktop first; a future authenticated Web client and remote Agent can be considered after local reliability is proven.

Out of scope for this upgrade:

- Order placement, amendment, cancellation, or exchange execution.
- Live/demo trading terminal, private exchange trading credentials, account balances, positions, or broker management.
- Autonomous or AI-driven trade execution.
- A second user/role/IAM system that duplicates TM Hub.
- Recreating the entire legacy V3.9 execution-oriented product inside Rust.

Use the old repository `tuanmjnh/tm-trading` and its V5.0 docs as product/UI/data-migration references only. Preserve its single-dashboard information architecture, but do not restore execution surfaces that the V5.0 read-only boundary removed.

---

## 1. Audit snapshot and confirmed findings

The following findings were confirmed by inspecting the repository at the audit snapshot above. Re-check every item against the checked-out source before changing it; the repository may have advanced since this snapshot.

### 1.1 Current CI status at the audited commit

GitHub Actions run:

- [CI run for `c187a1b`](https://github.com/tuanmjnh/tm-trading-rust/actions/runs/45924506865)

Observed job results:

| Job | Result | Evidence / interpretation |
|---|---|---|
| Rust workspace | `PASS` | `cargo fmt --all --check`, Clippy, workspace tests, release build, and OpenAPI drift check completed successfully in that run. |
| Live MongoDB AI jobs | `PASS` | TLS replica-set MongoDB test job completed successfully. This does not prove all repository integrations or the user's local database work. |
| Secret scan | `PASS` | Gitleaks ran and reported no leak in the commit diff. |
| Dependency audit | `FAIL` | RustSec reported 1 advisory, 5 unmaintained dependencies, and 2 unsoundness warnings. |
| Overall workflow | `FAIL` | The security job failed; the workflow is not green. |

The audit log identified `cookie 0.18.2` (`RUSTSEC-2026-0594`) as the advisory that caused the security job to fail. It also reported maintenance/soundness advisories involving `chrono`, `chrono-tz`, `fxhash`, `paste`, `proc-macro-error`, `glib 0.18.5`, and `rand 0.7.3`. Verify the current lockfile and `cargo tree -i` paths before changing dependencies. Do not blindly suppress advisories or perform a broad version upgrade without tests.

### 1.2 Windows packaging scripts are inconsistent

The repository contains both:

- `scripts/package.ps1` — the newer universal package script.
- `scripts/package-desktop-windows.ps1` — a dedicated Windows x64 packaging script.

They do not generate equivalent packages or lifecycle behavior.

Confirmed issues in the newer `scripts/package.ps1` at the audit snapshot:

- Its generated `.env.example` is only a small subset of the actual runtime configuration.
- It uses `TM_TRADING_AGENT_API_TOKEN`, while both the Management API and Agent runtime require `TM_TRADING_AGENT_TOKEN`.
- Its generated Windows `start-all-services.cmd` starts the API and Desktop but does not start `tm-trading-agent.exe`; consequently it does not start the worker fleet.
- It does not provide a matching complete lifecycle (status, graceful shutdown, process ownership) for the full service stack.
- The package script silently warns and continues when a release binary is missing instead of failing the package build.
- Its package README and configuration template do not accurately describe a complete MongoDB-backed local runtime.

The dedicated Windows packaging script is more complete: it includes the Agent, creates an environment loader, starts API + Agent + Desktop, and generates a stop script. However it still requires work:

- API readiness is checked by opening TCP port `8787`, not by calling the API HTTP readiness endpoint `GET /api/v1/health`.
- It continues launching Agent/Desktop after the TCP wait times out, which can disguise an API startup failure.
- The generated `.env` loader is a simplistic batch parser and must be reviewed for comments, blank lines, whitespace, quoted values, and values containing `=`.
- Its stop script uses broad `taskkill /F /IM` process-name matching. This can terminate another installation or an unrelated process with the same executable name, and it bypasses graceful Agent/worker shutdown.
- Its documentation says services are stopped cleanly even though the script force-kills processes.

**Required direction:** provide one canonical packaging flow and one canonical environment parser/lifecycle implementation. The universal script may delegate to the Windows-specific implementation for Windows. Do not keep two independent, contradictory launchers.

Relevant files:

- [`scripts/package.ps1`](https://github.com/tuanmjnh/tm-trading-rust/blob/main/scripts/package.ps1)
- [`scripts/package-desktop-windows.ps1`](https://github.com/tuanmjnh/tm-trading-rust/blob/main/scripts/package-desktop-windows.ps1)
- [`start-all-services.cmd`](https://github.com/tuanmjnh/tm-trading-rust/blob/main/start-all-services.cmd)
- [`apps/management-api/src/main.rs`](https://github.com/tuanmjnh/tm-trading-rust/blob/main/apps/management-api/src/main.rs)
- [`apps/agent/src/main.rs`](https://github.com/tuanmjnh/tm-trading-rust/blob/main/apps/agent/src/main.rs)

### 1.3 Development launcher does not respect the documented `.env` workflow

`scripts/dev.ps1` assigns hard-coded process environment values for locale, API URL/token, Agent token, MongoDB URI/name, database mode, worker enablement, source-of-truth flags, and selected worker settings. It does not load the root `.env` file as its primary configuration source.

Consequences:

- Provider keys and other user-defined values in `.env` are not reliably loaded into the runtime started by this script.
- User changes to database URI/name or local tokens may be overwritten by the script.
- A script-controlled run can differ from a manually launched run using the documented `.env` file.
- The script sets `TM_TRADING_LOG_FORMAT`, while the current `LogFormat::from_env()` implementation reads `TM_LOG_FORMAT`.

More seriously, `scripts/dev.ps1` deletes:

- `target/debug/data/agent/agent-state.json`
- `target/debug/data/agent/agent-state.json.bak`

The Agent checkpoint contains lifecycle/reconciliation state, including desired state, restart scheduling/budget and deterministic-failure quarantine. The development launcher must never automatically delete this checkpoint as a routine startup action.

The dev launcher currently checks that port `8787` is reachable over TCP. This is not sufficient to prove the API is healthy or storage-ready. It must call HTTP readiness and then verify Agent heartbeat and worker state.

### 1.4 Agent worker registration is opt-in and must be represented honestly

The runtime registry contains:

1. `sample-worker` — always registered; diagnostic/lifecycle worker, not a business data worker.
2. `market-worker` — registered only when `TM_TRADING_MARKET_WORKER_ENABLED` is enabled.
3. `research-worker` — registered only when `TM_TRADING_RESEARCH_WORKER_ENABLED` is enabled.
4. `news-worker` — registered only when `TM_TRADING_NEWS_WORKER_ENABLED` is enabled.
5. `ai-worker` — registered only when `TM_TRADING_AI_WORKER_ENABLED` is enabled.
6. `notification-worker` — registered only when `TM_TRADING_NOTIFICATION_WORKER_ENABLED` is enabled.

The Agent calls `start_service_for_launch()` for normal startup. That method honors persisted state and can decline to start a worker whose desired state is `STOPPED`, which is `retry_blocked`, whose restart budget is exhausted, or whose retry time has not arrived. `--start all` is not permission to erase or ignore persisted operator intent.

The Desktop currently calculates the displayed service ratio from the returned snapshot rows (`ready_services_count / rows.len()`). That denominator is the set of reported snapshots; it is not necessarily all six possible definitions, nor does it distinguish business workers from the sample diagnostic worker.

**Required direction:** show enabled, registered, spawned, process-alive, running, ready, degraded, failed, stopped, disabled/not-registered, and blocked separately. Never label a worker as failed merely because it is disabled. Exclude `sample-worker` from the business-worker readiness KPI, but keep it visible under diagnostics/service runtime.

### 1.5 Dashboard Summary currently contains synthetic or misleading metrics

`apps/management-api/src/system.rs::dashboard_summary()` and `crates/contracts/src/dashboard.rs` exist. The typed API client has `dashboard_summary()`, but `apps/desktop/src/main.rs` does not call it at the audited snapshot.

The implementation currently includes confirmed correctness problems:

- `tracked_symbols` is forced to `3` when no watchlist symbols exist.
- `total_candles` is calculated as `100 * tracked_symbols`; it is not queried from the `candles` collection.
- `last_candle_at` is set to `Some(now)`; it is not the actual latest candle timestamp.
- `total_events` is assigned `events_24h.max(1)`, so a database with zero events can report one event.
- `total_articles` is assigned the count from the last 24 hours, not the all-time total implied by the field name.
- AI job counts are derived from a bounded list of at most 100 jobs; briefing total is derived from a list of at most 10. These are not all-time counts.
- `last_sent_at` is populated from the notification summary's `generated_at`, which is the summary calculation time, not proof of the last successful delivery.
- Multiple repository errors are converted to default lists or zero values with `unwrap_or_default()` / `unwrap_or(0)`, so a database error can appear as an empty dataset.
- Some data reads use hard-coded owner scope `default` rather than consistently using the authenticated owner/subject or configured local owner scope.

These behaviors violate the product requirement that every displayed number must be real, sourced, and time-aware. Fix them before using this endpoint as the dashboard's KPI source.

### 1.6 Desktop is a one-page Bento dashboard, but still mostly shows latest records

The app has already moved away from the old tabbed shell and now contains:

- Four KPI cards (Market, Signal, News, AI Briefing).
- Market Pulse.
- Service Fleet.
- Funding/Liquidation summaries.
- Market Intelligence summary.
- Latest Signal, News, and AI Briefing cards.
- Existing Modal and Slideover wrappers and several detail/configuration Slideovers.

But the core dashboard still lacks the full information surfaces expected from the old V5 single-dashboard spec:

- There is no full first-class Watchlist table on the primary dashboard. `WatchlistCard` is used in the watchlist management modal.
- Signal Center on the primary dashboard is primarily a latest-event card rather than a full event list/table with useful filtering and pagination.
- News & Events shows a latest article card, while the full `NewsPanel` is inside a Slideover.
- AI Briefing similarly emphasizes the latest briefing and requires opening detail/config panels for more.
- The Dashboard does not consume the existing aggregate `/api/v1/dashboard/summary` endpoint.

Do not solve this by creating multiple pages or restoring the old complex navigation. Complete one useful, high-density dashboard and use dropdown actions, Modal and Slideover for details/configuration.

### 1.7 Documentation contains stale or conflicting claims

Confirmed examples to reconcile against source:

- `docs/operations/service-catalog.md` says the Agent runtime is not connected to the Management API, durable operation repository, or service snapshot persistence. The current Agent runtime receives a Management API client when launched with `--api-url` and sends heartbeat/commands.
- Notification Worker docs still describe older plural variables such as `TM_TRADING_NOTIFICATIONS_POLL_MS` and `TM_TRADING_NOTIFICATIONS_LEASE_MS`; current Agent allowlist uses singular `TM_TRADING_NOTIFICATION_CLAIM_MS`, `TM_TRADING_NOTIFICATION_HEARTBEAT_MS`, and `TM_TRADING_NOTIFICATION_LEASE_MS`.
- Current API main reads `TM_TRADING_API_BIND` and defaults to `127.0.0.1:8787`. `.env.example` includes `TM_MANAGEMENT_API_BIND`, which is not the API main's binding variable.
- `crates/config/src/config.rs` has a separate typed config surface using `TM_API_BIND` and a default `127.0.0.1:4101`. Determine whether this crate is actively used by any runtime. If not, remove or integrate it deliberately; do not leave competing, undocumented bind sources.
- `LogFormat::from_env()` reads `TM_LOG_FORMAT`; the dev launcher also sets a different legacy variable name.
- `docs/configuration/overview.md` says launch scripts automatically load `.env`; this is not true for `scripts/dev.ps1` in the audited source.
- README references the Windows-specific package script while the newer universal package script creates a different and incomplete launch package.
- `docs/migration/source-inventory.md` records a legacy source audit dated 2026-11-17. The legacy repo continued to receive changes after that date; refresh the migration map only when source inspection is available, and do not claim unverified parity.

### 1.8 Local auth is not yet TM Hub authentication

`apps/management-api/src/auth.rs` currently compares the incoming Bearer token against configured local user/Agent tokens. The local user token is granted all current `trading.*` capabilities in the local auth implementation.

This is suitable only as an explicitly local development/operator mode. It does not implement Hub JWT/JWKS verification, Hub session semantics, or production RBAC mapping.

Do not claim the current implementation is TM Hub-integrated just because `docs/migration/tm-hub-integration-map.md` describes the intended target. Keep P0/P1 focused on a reliable local app. Mark remote/public exposure as blocked until actual Hub auth, revocable per-installation Agent identity, and security tests exist.

---

## 2. Target user experience and operational contract

### 2.1 One-click Windows startup

The user's primary experience must become:

1. Extract the release archive.
2. Copy `.env.example` to `.env` and provide local MongoDB and optional provider/Telegram configuration.
3. Double-click `start-all-services.cmd`.
4. The launcher performs preflight, starts the API, waits for HTTP readiness, starts the Agent, waits for Agent heartbeat/service snapshots, then opens Desktop.
5. Desktop clearly reports which services are disabled, starting, running, ready, degraded, blocked, or failed.
6. Closing Desktop must not unexpectedly stop the Agent or workers.
7. `stop-all-services.cmd` requests graceful Agent shutdown, lets workers drain, then stops API only after the Agent is stopped.

If a required dependency is missing, do not open an apparently normal but empty Dashboard. Display a clear startup diagnostic and preserve logs/state for repair.

### 2.2 Service state vocabulary

Keep these dimensions separate:

- `desired_state`: operator intent (`RUNNING` / `STOPPED`).
- `observed_state`: actual process state (`STARTING`, `RUNNING`, `STOPPING`, `STOPPED`, `FAILED`, `UNKNOWN`).
- `readiness`: functional state (`READY`, `DEGRADED`, `NOT_READY`, `UNKNOWN`).
- `registration`: whether the worker definition is registered/enabled for this Agent.
- `dependency_state`: MongoDB/provider/AI/Telegram dependencies reachable or missing.
- `last_heartbeat_at`, `last_success_at`, `last_error_at`, `last_error_code`, `restart_count`, `next_restart_at`, `retry_blocked`.

`RUNNING` is not `READY`. A process-alive check alone is not functional readiness. `READY` must require the worker's defined capability and successful-cycle evidence. A skipped cycle or merely existing process must not be counted as a successful cycle.

### 2.3 Honest service counts

Use separate counts in the dashboard:

- Enabled business workers.
- Registered business workers.
- Running business workers.
- Ready business workers.
- Degraded/failed/blocked business workers.
- Disabled business workers.
- Sample/diagnostic worker state shown separately.

Do not hard-code the denominator to six if some workers are intentionally disabled. Do not include `sample-worker` in the business-worker readiness numerator/denominator. If the expected set cannot be established from Agent configuration, say `N registered` and show disabled/unreported definitions separately.

### 2.4 Data truth rules

For every number or data row shown in UI:

- Use the authoritative repository/provider result, not a calculated placeholder.
- Show its meaning, unit, source, and as-of/observed timestamp where applicable.
- Distinguish last closed candle price from current/live quote. Do not label a candle close as a live price.
- Distinguish venue-reported measurements from derived estimates (especially liquidation zones, open interest, funding, regime, or sentiment).
- Keep `published_at` distinct from `ingested_at` for news.
- Keep `detected_at`/`observed_at` distinct from ingestion time for research events.
- Mark data `STALE` based on a documented threshold; do not update timestamps merely because the UI refreshed.
- Show `NO_DATA` when no data exists, `PARTIAL` when some components failed, and `ERROR` when the source failed. A read failure must not silently become zero.
- A true numeric zero is different from missing, unknown, or failed.

---

## 3. Phase P0 — Make development and release startup deterministic

**Priority:** Critical. Do this first.  
**Goal:** A clean Windows x64 machine with the documented dependencies can start the full local application from one supported launcher, and the same config behaves in Development and packaged release.

### 3.1 Establish one canonical configuration contract

Audit all environment reads in:

- `apps/management-api`
- `apps/agent`
- `apps/desktop`
- `workers/*`
- `crates/config`
- all `scripts/*`
- every configuration and deployment document.

Create or update a single canonical source-of-truth file, preferably the root `.env.example`, and make both dev and release launchers use the same variable names and defaults. Derive the reference from actual source reads, not by copying the current docs.

At minimum, reconcile these keys:

| Concern | Runtime/current naming that must be verified |
|---|---|
| API bind | `TM_TRADING_API_BIND` in current API main; compare with `TM_MANAGEMENT_API_BIND` and `TM_API_BIND` |
| Desktop API URL | `TM_TRADING_API_URL` |
| Local user token | `TM_TRADING_LOCAL_API_TOKEN` |
| Agent token | `TM_TRADING_AGENT_TOKEN` (not `TM_TRADING_AGENT_API_TOKEN`) |
| Local owner/subject | `TM_TRADING_LOCAL_API_SUBJECT`, and how it maps to research owner scope |
| Logging | `TM_LOG_FORMAT` (current `LogFormat::from_env` reader) |
| Storage | `TM_TRADING_STORE`, `TM_DATABASE_URI`, `TM_DATABASE_NAME`, `TM_STORAGE_ALLOW_INSECURE_DEV` |
| Worker flags | `TM_TRADING_MARKET_WORKER_ENABLED`, `TM_TRADING_RESEARCH_WORKER_ENABLED`, `TM_TRADING_NEWS_WORKER_ENABLED`, `TM_TRADING_AI_WORKER_ENABLED`, `TM_TRADING_NOTIFICATION_WORKER_ENABLED` |
| Market | `TM_TRADING_MARKET_*` including provider, symbols, timeframe, bars, cycle, timeout, heartbeat, source-of-truth |
| Research | `TM_TRADING_RESEARCH_*` including methods, owner scope, symbols, timeframe, bars, cycle, timeout, heartbeat, source-of-truth |
| News | `TM_TRADING_NEWS_*` including limits, polling/cycle, timeout, heartbeat, source-of-truth |
| AI | `TM_TRADING_AI_CLAIM_MS`, `TM_TRADING_AI_HEARTBEAT_MS`, `TM_TRADING_AI_LEASE_MS`, dynamic `TM_TRADING_AI_*` secret-reference variables and supported provider API key names |
| Telegram | `TM_TRADING_TELEGRAM_BOT_TOKEN`, `TM_TRADING_TELEGRAM_CHAT_ID`, `TM_TRADING_TELEGRAM_BASE_URL` and current Notification Worker claim/heartbeat/lease variables |
| Agent paths | `TM_AGENT_ID`, `TM_WORKER_DIR`, `TM_AGENT_STATE_DIR` or the actual CLI/environment names after source verification |

Rules:

- No documented alias unless the runtime actually supports it or the launcher translates it explicitly.
- A variable must have one canonical name. Keep backward-compatible aliases only if they are covered by tests and migration notes.
- Mark each variable `required`, `optional`, or `conditionally required`; include type, default, accepted values, owning process, forwarded worker(s), secret status, and validation behavior.
- Do not place real keys or passwords in the checked-in template.
- Use obvious dummy local tokens only in tests/examples; generate or request installation-local values for a release where appropriate.
- Validate required values before launching processes. Missing secrets should be reported by variable name, never by printing their value.
- Avoid loading arbitrary environment keys into every worker. Preserve `env_clear()` and narrow worker-specific allowlists.
- Confirm that `GEMINI_API_KEY`, `OPENAI_API_KEY`, `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY`, and the `TM_TRADING_AI_*` namespace are forwarded only to the AI Worker when the runtime supports them.
- Confirm that Telegram secrets reach only the API/Notification Worker as intended and do not appear in Desktop state or logs.

### 3.2 Implement a robust `.env` loader

The existing generated batch parser is too limited to be the only configuration parser.

Prefer a PowerShell-based launcher/configuration loader for Windows and a small shared script contract for other platforms. A `.cmd` file can call PowerShell. The loader must:

- Read root/package `.env` from a predictable location.
- Ignore blank lines and comment lines.
- Parse the first `=` only, preserving any later `=` inside a value.
- Handle whitespace and a documented quoted-value policy.
- Reject invalid variable names and malformed lines with line numbers.
- Never echo secret values.
- Define precedence explicitly: process environment overrides `.env`; `.env` overrides safe defaults.
- Apply the same variable names to API, Agent, Desktop and the intended worker allowlists.
- Not silently use a different config when launched by double-click versus PowerShell.

Do not implement a second custom dotenv parser in multiple scripts. Centralize it and test it.

### 3.3 Fix `scripts/dev.ps1`

Required changes:

- Load the root `.env` using the canonical loader.
- Add explicit parameters for `-EnvFile`, `-ApiUrl`, `-Locale`, `-Watch`, `-Clean`, and optionally `-SkipBuild`; preserve user configuration unless a parameter explicitly overrides it.
- Do not unconditionally replace MongoDB URI, database name, tokens, worker flags, provider keys, or locale.
- Do not remove `agent-state.json` or `.bak` on startup.
- Provide a deliberate diagnostic/recovery command for a retry-blocked worker; never erase state as a generic fix.
- Build every required executable and fail if any expected binary is missing.
- Start API, wait for HTTP readiness at the actual route `GET /api/v1/health`.
- Distinguish liveness from storage readiness. Do not treat an open TCP port as health.
- Start Agent with a deterministic worker directory and dedicated state directory.
- Wait for Agent heartbeat and service snapshots; do not launch Desktop before the startup result is known unless the user explicitly selects a degraded/diagnostic mode.
- Start Desktop using the exact same API URL and local token that API startup received.
- Track the child process IDs owned by this specific dev run.
- Do not terminate all same-named processes on cleanup. Stop only the child processes launched by this script or use a scoped process registry.
- Use correct `TM_LOG_FORMAT`; remove or intentionally support stale `TM_TRADING_LOG_FORMAT` aliases.
- Keep a stable log directory and rotate/append logs safely.

### 3.4 Consolidate package scripts

Create one canonical release packaging path:

- `scripts/package.ps1` is the documented entry point.
- On Windows, it delegates to or uses the tested Windows packaging implementation.
- Do not generate a reduced `.env.example` inline if a canonical repository template already exists. Copy the full canonical template.
- Verify all required release executables exist before archiving. Missing binary means package failure, not a warning-and-continue package.
- Include a README with prerequisites, MongoDB setup, first-run configuration, startup, shutdown, logs, support bundle, and security note.
- Include start, stop, status, doctor, and desktop-only launch scripts.
- Include exact path layout for `bin/`, `data/`, `logs/`, and configuration.
- Ensure `worker_dir` points to the directory that contains all worker executables.
- Ensure `state_dir` is stable and outside `bin/` when practical, e.g. `<install-or-user-data>/data/agent`; preserve it between updates.
- Ensure WebView2 checks are visible and actionable.
- Verify release archive works from a path containing spaces and from a non-admin Windows account.
- Do not bundle user secrets in release artifacts.

### 3.5 Startup order and stop lifecycle

The launcher must use this order:

1. Load/validate configuration.
2. Verify binaries, writable data/log directories, required runtime (WebView2), MongoDB connectivity, and port availability.
3. Start Management API with `TM_TRADING_STORE=mongodb` when durable local mode is intended. Never silently fall back to memory for a normal packaged installation.
4. Wait for `GET /api/v1/health` to return HTTP 200. If unhealthy/timeout, stop the just-started API and show its log path. Do not continue as success.
5. Start Agent with `--api-url <configured URL> --start all`, `TM_TRADING_AGENT_TOKEN`, configured worker directory, and stable Agent state directory.
6. Wait for Agent heartbeat and service snapshots using an authenticated API check or a dedicated status endpoint. Verify enabled/registered services and their actual state. Report blocked workers and continue only if the app's degraded-startup policy explicitly allows it.
7. Launch Desktop with the same `TM_TRADING_API_URL` and local user token.

Shutdown order:

1. Request graceful Agent shutdown using a documented control mechanism or signal.
2. Agent drains/stops its workers through the existing worker IPC protocol.
3. Confirm the workers and Agent have exited.
4. Stop the Management API.
5. Stop Desktop only when requested.

Do not use `taskkill /F /IM` against every `tm-trading-*.exe` as the default stop operation. Scope shutdown to this installation and process IDs. Force termination is a last resort, logged and reported.

### 3.6 Add `scripts/doctor.ps1`

Implement a preflight/diagnostic command that is read-only by default. It must not clear state, change MongoDB documents, start providers, send Telegram messages, or restart workers unless the user selects an explicit action.

It should report at least:

| Check | Expected output |
|---|---|
| Repository/package version | version, commit SHA, platform, architecture |
| Binary inventory | each API/Agent/Desktop/worker executable exists and version matches |
| Runtime prerequisites | OS, WebView2 availability/version, writable directories |
| Config validation | variable presence/validity, source of value (process/.env/default), secret masked |
| API port | configured bind/port availability |
| API liveness/readiness | HTTP status and sanitized result |
| MongoDB | connection, database name, topology/transaction readiness as needed; no password in output |
| Agent | process, Agent ID, API URL, state directory, lock status, heartbeat freshness |
| Worker inventory | enabled/registered/disabled/unreported per definition |
| Worker health | desired, observed, readiness, heartbeat age, last success, exit code, restart count, quarantine/block reason |
| Provider health | configured/enabled and last successful test, where readable |
| AI readiness | connected profile/model state, configured key present/missing (never value) |
| Telegram | token present/missing, chat configured/missing, test state if a test was explicitly run |
| Logs | paths and timestamps, secret scan/redaction status |

Use status labels `PASS`, `WARN`, `FAIL`, `BLOCKED`, `DISABLED`, `UNKNOWN`. A missing optional AI key must not make the Market Worker itself fail.

Expected command examples:

```powershell
.\scripts\doctor.ps1
.\scripts\doctor.ps1 -Detailed
.\scripts\doctor.ps1 -CheckProviders
```

A provider or Telegram network test must be opt-in and bounded; `doctor` without flags must remain safe and read-only.

**P0 acceptance:** a clean installation can be built, extracted, configured, started, inspected, and stopped without deleting Agent state or relying on undocumented shell variables.

---

## 4. Phase P1 — Correct runtime readiness and service diagnosis

**Priority:** Critical.  
**Goal:** The user can see exactly which service is disabled, not registered, failed to spawn, running, not ready, blocked, or fully ready, with a real reason.

### 4.1 Make startup inventory explicit

The current heartbeat contains service snapshots, but disabled/unregistered services are not represented as a complete inventory. Extend the Agent/API read model carefully so the server can distinguish:

- Definitions supported by this Agent binary.
- Definitions enabled by configuration.
- Definitions registered by the current registry.
- Processes successfully spawned.
- Current observed/readiness states.
- Disabled services and configuration reasons.

Preserve service snapshot schema compatibility or add a versioned DTO/schema migration. Do not synthesize `FAILED` for disabled services.

The expected local business-worker set is Market, Research, News, AI, Notification. `sample-worker` is a diagnostic worker and must not be included in business readiness ratios.

### 4.2 Diagnose worker startup failures

For every start attempt capture structured, secret-redacted details:

- Worker definition ID and executable path.
- Binary existence/version and executable identity.
- Whether enabled/registered.
- Environment keys present (names only, never values).
- Dependency checks.
- Spawn attempted/result.
- Startup timeout, handshake result and protocol version.
- Process ID/alive state.
- Heartbeat and last successful cycle.
- Last exit code and sanitized failure class.
- Restart count, next retry and `retry_blocked` status.

Check the Agent's per-worker environment allowlists against actual worker source reads. The Agent intentionally calls `env_clear()`; if a required key is not allowlisted, the worker will not receive it. The AI Worker may receive common supported provider key names and `TM_TRADING_AI_*`; keep that behavior limited to AI Worker. The Notification Worker receives only notification/Telegram configuration.

### 4.3 Preserve deterministic failure quarantine

The Agent intentionally quarantine-blocks deterministic configuration/protocol/identity rejection and honors persisted desired state/retry budget. Preserve those safety semantics.

Provide a supported operator action for retrying a blocked service after configuration correction. The operator action must:

- Be explicit and auditable.
- Require the service control capability.
- Preserve previous failure evidence/history.
- Reset only the required retry/block fields according to domain invariants.
- Never delete the entire Agent state file.

If exposing this through the Management API requires a new operation/action contract, add it version-safely and update OpenAPI/tests.

### 4.4 Correct API health and startup observability

Use the existing endpoints:

- `GET /api/v1/health/liveness` for process liveness.
- `GET /api/v1/health` for readiness/storage verification.
- `GET /api/v1/services` for current snapshots.

Add or improve a safe startup/status endpoint if needed to expose Agent registration inventory and freshness. Protect it with the proper capability. Never expose secret values.

API readiness must fail if the storage dependency is required but unavailable. A successful port bind alone must not become a green API state.

### 4.5 Worker-specific acceptance

**Market Worker**

- Uses configured public Binance/OKX provider definition and symbols.
- Validates provider response and filters still-forming candles.
- Writes only closed candles into `candles`.
- `TM_TRADING_MARKET_SOURCE_OF_TRUTH` is required according to current source-of-truth guard.
- Records provider health, cycle timestamp, last successful store, item count, and error class.
- Never claims READY before first valid successful data cycle.

**Research Worker**

- Reads only valid persisted closed candles.
- Applies selected configured methods.
- Uses the configured owner scope consistently.
- Persists research events with method/version/input snapshot/source/time/quality.
- Does not mark a skipped/no-input cycle as success.

**News Worker**

- Loads allowed/enabled source definitions under current licensing/rights gate.
- Fetches within configured source/item/timeout limits.
- Stores publisher, canonical URL, published time and ingested time.
- Does not claim success if no source was enabled or no valid feed could be read (according to current readiness contract).

**AI Worker**

- Consumes only durable queued AI jobs.
- Validates task route, provider, model, credential presence, provider timeout and output limits.
- Saves evidence-bound briefing and job terminal status.
- Reports a sanitized reason for missing key, invalid route, disabled model, timeout, quota or provider failure.
- Never writes synthetic briefing results.

**Notification Worker**

- Reads durable notification outbox.
- Uses the supported Telegram configuration and validates destination.
- Sends test/real informational notifications only when configured.
- Records attempts, terminal state and delivery logs.
- Does not claim a message is sent because a client object exists; require confirmed Telegram API response.

### 4.6 P1 acceptance

- Every worker's `DISABLED`, `NOT_REGISTERED`, `STARTING`, `RUNNING`, `READY`, `DEGRADED`, `FAILED`, and `BLOCKED` states are distinguishable.
- A restart does not erase prior failure evidence or operator STOPPED intent.
- A user can diagnose 3/6 (or any ratio) from an explicit service inventory and exact per-worker reason.
- API readiness, Agent heartbeat, and worker readiness are separate signals.

---

## 5. Phase P2 — Replace synthetic Dashboard Summary with real metrics

**Priority:** Critical before Dashboard KPI work.  
**Goal:** All visible numbers are real, correctly named, owner-scoped, bounded, and explainable.

### 5.1 Redesign the dashboard summary contract

Keep `/api/v1/dashboard/summary` as the aggregate endpoint unless source review identifies a better existing contract. Extend the DTO with per-section status/provenance, for example:

- `status`: `OK | PARTIAL | EMPTY | STALE | ERROR`.
- `generated_at`: when the API assembled the response (not the last data event).
- `as_of` / `last_observed_at`: actual underlying source timestamp where meaningful.
- `source`: collection/provider/read model name.
- `error_code`: sanitized stable error code when one panel cannot be queried.
- Explicit count semantics: all-time vs last 24 hours vs current queue vs retained history.

Do not add fields with guessed values. A DTO must say what each count means.

### 5.2 Add repository operations for real counts/aggregates

Current repository interfaces are primarily list/recent-oriented. Add count/aggregate methods where needed, with matching memory and MongoDB implementations. Examples:

- `CandleRepository`: count matching candle rows and actual maximum `openTime`/close-time for configured symbols/timeframe; handle indexes and time bounds.
- `ResearchEventRepository`: all-time count and count since a timestamp, with owner scope and filter semantics matching the list API.
- `NewsItemRepository`: all-time count, recent count, and actual latest `ingestedAt` (optionally latest `publishedAt` separately).
- `NewsSourceRepository`: total and enabled source counts; surface query failure distinctly.
- `AiJobRepository`: status counts over an explicitly defined scope/time window without silently capping to the latest 100 jobs.
- `AiBriefingRepository`: all-time/current retained count and actual most recent `generatedAt` without treating limit 10 as the total.
- `NotificationOutboxRepository` / log repository: actual queue counts, failed/dead-letter counts, successful deliveries and last confirmed delivery time. Do not use summary-generation time as last delivery time.
- `ServiceSnapshotRepository`: last heartbeat age and count semantics, with registry/disabled state supplied separately by Agent inventory.

Implement database-side aggregation/counts with appropriate indexes rather than fetching entire unbounded collections into API memory. Provide equivalent in-memory repository semantics for tests.

### 5.3 Fix owner/tenant scoping

- Use the authenticated `auth.subject()` or the explicitly configured local owner scope consistently.
- Do not hard-code `default` inside an endpoint if it bypasses the authenticated subject.
- Confirm how local `TM_TRADING_LOCAL_API_SUBJECT` maps to `TM_TRADING_RESEARCH_OWNER_SCOPE` and watchlist ownership.
- Test that one owner cannot see another owner's watchlists, research events, briefings, or notifications where ownership applies.
- Do not merge different owners' metrics into an unscoped dashboard by accident.

### 5.4 Remove every synthetic metric

Specifically remove/fix all of the following from the current summary implementation:

- Do not default tracked symbols to `3` when no watchlist exists.
- Do not calculate candles as `100 * tracked_symbols`.
- Do not set last candle time to `now`.
- Do not force research event total to at least `1`.
- Do not call a last-24-hour news count `total_articles`.
- Do not call a bounded list length an all-time AI job/briefing count.
- Do not use `notification summary.generated_at` as `last_sent_at`.
- Do not turn repository errors into `0` or an empty list without a visible error/partial status.

If a true count or timestamp is not currently queryable, add the repository method or return `null`/`UNKNOWN` with a `NOT_AVAILABLE` reason. Never fabricate it.

### 5.5 Add contract tests for exact metric semantics

For each summary metric test:

1. Empty repository returns zero only when the query succeeded and collection is truly empty.
2. Repository failure returns `ERROR` or `PARTIAL`, not `0` masquerading as a successful query.
3. A count larger than the list limit returns the true count.
4. `last_*_at` comes from the actual latest record, not request time.
5. All-time and recent counts differ correctly when fixtures cross the 24-hour boundary.
6. Owner scoping excludes other owners.
7. Notification `last_sent_at` is derived from an actual successful delivery record.
8. Candle latest time is derived from actual stored closed candles.
9. Unknown timestamps remain null/unknown.
10. OpenAPI snapshot is regenerated and checked.

There were no dedicated Dashboard Summary API tests identified in the audited `apps/management-api/tests/api.rs`; add them.

### 5.6 Dashboard polling strategy

The Desktop currently polls several endpoints in a repeated two-second loop and does not call `dashboard_summary()` even though the API and client method exist.

Use the aggregate endpoint for overview KPIs and keep individual endpoints for detailed lists/panels. Avoid polling every detailed endpoint every two seconds.

Suggested tiering (tune using actual cost and API behavior; not a rigid requirement):

| Data | Refresh policy |
|---|---|
| API/service health and pending operation | Frequent, bounded, e.g. 2–3 seconds while visible |
| Market overview/pulse | e.g. 5–10 seconds or source cycle-aligned |
| Research events list | e.g. 10–20 seconds; refresh immediately after a known successful research cycle if an event signal exists |
| News and briefing lists | e.g. 30–60 seconds or on user refresh/event |
| AI providers/models/routes | On open/config mutation plus slow background refresh |
| Notifications summary/logs | e.g. 10–20 seconds; test/send action returns immediate result |
| System diagnostics/support bundle | On demand, not every tick |

Requirements:

- Polling must be cancellable when a panel is closed or Desktop exits.
- Do not start concurrent duplicate polling requests for one section.
- Backoff on API/network failure.
- Preserve last known good data but visibly mark it `STALE` and show its actual timestamp.
- A new UI refresh timestamp is not a new data timestamp.
- Do not block the whole dashboard if one panel errors.

---

## 6. Phase P3 — Complete the one-page Dashboard and Control Center

**Priority:** High after P0/P1 and metric correctness.  
**Goal:** Bring the Rust Desktop UX closer to the old TM Trading V5.0 single-dashboard product, without restoring excluded execution functionality.

### 6.1 Dashboard information architecture

Use one primary Desktop page. No new top-level module navigation for each data area. Keep current Dioxus Desktop shell and visual direction; refine rather than redesign from scratch.

Required visible panels:

1. **Header / global status** — product title, connection state, last refresh, overall system status, language switch, one Control Center entry, compact actions dropdown.
2. **KPI strip** — market freshness, tracked symbols, research events (with explicit time window), new news, AI jobs/briefings, notifications, worker readiness. Every number is sourced.
3. **Market Overview / Watchlist** — watchlist table with symbol, latest closed price (or clearly identified live quote), change, volume where available, timeframe, latest observation time, source/freshness, latest research event.
4. **Signal Center** — actual research event list/table, newest first, filter/search by symbol, method, direction, timeframe, quality, freshness and time; bounded pagination/virtualization.
5. **Market Pulse** — movers, volatility, volume/breadth as supported by actual endpoints; funding, OI and liquidation observations clearly identify source and whether a value is estimated or venue-reported.
6. **News & Events** — visible article list with title, publisher, market category, publication time, ingestion time, source link, duplicate/cluster relationship and source health.
7. **AI Briefings** — recent evidence-backed briefing summaries, provider/model/time, input references, queued/running/failed job counts, stale/missing evidence warnings.
8. **System Health** — API, MongoDB, Agent and worker states with last heartbeat, last successful cycle, error and restart history. Keep compact on the main page; full detail in Control Center.

Do not render entire datasets. Use pagination/virtualization, clear sort, search and filters. Main page should expose enough live information without forcing the user to open a Slideover just to see whether there are signals or news.

### 6.2 Data display standards

For market rows:

- Label candle close as `Last Closed` or equivalent. Only label a price as live if a live quote endpoint actually supplies it.
- Show symbol, price, change, timeframe, volume/quote volume when available, provider/source, and `asOf`.
- Show `—` or `No data` for missing values, never fabricated values.

For research rows:

- Show symbol, method, direction/bias, event type, score/quality, timeframe, detected/observed time, age, source snapshot, freshness and status.
- Click row -> Research Event detail Slideover.
- Preserve exact evidence and method/version provenance.

For news rows:

- Show title, source/publisher, market group, published time and ingested time as distinct fields, source URL, event/cluster metadata and age.
- Click row -> News detail Slideover.

For AI briefings:

- Show short summary, task, provider/model, generated time, input snapshot, referenced news/research IDs, fact-vs-interpretation and evidence age.
- Queue status must be explicit; `QUEUED` is not a completed briefing.

### 6.3 Dropdown Actions / Modal / Slideover

Reuse current components:

- `apps/desktop/src/dropdown.rs`
- `apps/desktop/src/modal.rs`
- `apps/desktop/src/slideover.rs`

Do not add a UI component dependency unless an audited gap cannot be solved with the current Dioxus components.

**Dropdown Actions** are for quick, contextual operations:

- Refresh current panel.
- Test connection/provider.
- Load models/check quota where supported.
- Retry a failed/blocked worker after a clear confirmation.
- View logs / copy diagnostics.
- Open configuration.

**Modal** is for:

- Short forms and quick field edits.
- Add/edit watchlist.
- Add/edit provider or model metadata.
- Confirmation with clear impact.
- Telegram test destination/message.

**Slideover** is for:

- Research event detail and provenance.
- News article and event detail.
- AI briefing detail and job trace.
- Worker detail/logs/history.
- Long provider/model configuration.
- Notification history.
- Unified Control Center.

Overlay requirements:

- One primary overlay at a time.
- No modal-on-modal-on-slideover stacking.
- Stable typed overlay state and payloads.
- Save/cancel, loading, validation, error retention and disabled states.
- Keyboard Escape/Tab behavior, focus restoration, accessible labels, predictable close behavior.
- Dirty-form confirmation for unsaved changes.
- Keep secrets masked and never return their raw values to the UI.

### 6.4 One unified Control Center

Create one Control Center Slideover with these internal sections/tabs:

1. **Services** — registration, desired/observed/readiness, dependency status, worker enable/disable config, start/stop/restart, retry blocked, logs, operations history, last successful work.
2. **Data Sources** — provider definitions/instances, capabilities, enabled state, base URL (safe), timeout, last probe, latency, last success, sanitized failure reason and fallback priority.
3. **AI Providers & Models** — connected providers only in the active provider list; provider CRUD; model CRUD; default model per task/provider; enable/disable; provider/model tests; model discovery if supported; quota only when the provider actually exposes a supported quota endpoint; search and pagination for large model catalogues; modal/slideover detail.
4. **News Sources** — enabled state, source health, last fetch, article count, retry, rights/license state, URL and source metadata.
5. **Notifications** — Telegram configuration status, masked credential presence, destination test, outbox counts, delivery logs, retry/dead-letter state.
6. **Storage & Retention** — database name, collection counts/size if supported, data retention and log sizes; no direct destructive delete actions without explicit guarded maintenance workflow.
7. **Settings & Diagnostics** — sanitized runtime config, build/commit, API/storage health, WebView2, support bundle, backup/restore, locale and log level.

Do not show a provider as connected merely because a profile document exists. Distinguish `configured`, `credential_present`, `test_passed`, `models_available`, `default_model`, and `quota_known`.

### 6.5 Refactor Desktop incrementally

`apps/desktop/src/main.rs` is approximately 2,300 lines in the audited snapshot and contains app state, polling, actions, layout and overlay composition. Refactor gradually into focused modules such as:

- `dashboard/` — composition and KPI/data state.
- `market_panel.rs` — overview, pulse, watchlist.
- `research_panel.rs` — event list and details.
- `news.rs` — already exists; connect list to visible panel.
- `ai_briefings.rs` and `ai_providers.rs` — reuse existing modules.
- `control_center.rs` — unified tab/overlay host.
- `service_health.rs` — service inventory, status and actions.
- `polling.rs` / app state module — refresh schedule and cancellation.

Keep public component signatures stable where practical. Do not split files only to move code without clarifying ownership/state responsibilities. Do not perform a massive rewrite of all RSX in one commit.

### 6.6 P3 acceptance

- Main page visibly shows real Watchlist, Signal Center and News lists, not only latest records.
- Every panel supports loading, empty, partial, stale and error states.
- One Control Center manages configuration and operational actions.
- Existing Modal, Slideover and Dropdown wrappers are reused.
- The UI does not display any live/demo trading order or account controls.
- UI can remain usable when one API panel returns an error.
- Polling does not overload local API/DB or produce overlapping requests.

---

## 7. Phase P4 — AI Provider and Telegram workflow correctness

**Priority:** High, but after core app startup and data truth.

### 7.1 AI Provider/Model workflows

Audit current AI CRUD and provider/model routes, then finish end-to-end UX:

- Show only enabled/configured providers in the connected-provider summary, while preserving a separate catalogue/add-provider action.
- Add/edit/delete provider profiles and models using current API contracts.
- Mask secrets; store secret references/environment variable names, never expose raw key values in list/detail responses.
- Ensure `api_key_env` maps to an allowed secret variable and the Agent forwards the value only to the AI Worker.
- Provider test must perform a bounded real protocol request and return a sanitized outcome.
- Model test must use the selected provider/model and bounded input/output.
- Model discovery/load-all must be supported by a provider capability. If the provider adapter does not implement discovery, say `UNSUPPORTED`; do not fake a model list.
- Quota must be `SUPPORTED`, `UNSUPPORTED`, or `UNKNOWN`. Do not infer quota from an empty response.
- Model list must support search and bounded pagination/scrolling. Do not fetch unbounded model catalogues on every poll.
- Default model must be explicit per AI task route, not simply one global text label.
- Task route should show provider/model fallback order, timeout, output limit and enabled state.
- Any route change must be persisted and reflected in the next actual job, not only in UI state.

### 7.2 AI job lifecycle

Verify the complete path:

`Desktop create job -> Management API validates -> MongoDB durable queue -> AI Worker claims lease -> provider/model generation -> evidence validation -> briefing persisted -> job terminal state -> Desktop updates`.

Add end-to-end tests for:

- Missing key.
- Disabled provider/model.
- Invalid task route.
- Provider timeout/HTTP error.
- Fallback attempt.
- Evidence unavailable/stale.
- Job lease expires and safely retries.
- Duplicate idempotency key.
- Successful briefing with evidence refs.
- Secret redaction in logs/errors/support bundle.

Never create a successful briefing from a mock/static string outside explicit test fixtures.

### 7.3 Telegram

Verify the path:

`Desktop sends test -> API accepts -> Telegram client calls Bot API -> verified result -> UI displays delivered/failure -> logs persist`.

Test missing token, missing chat ID, invalid token, invalid destination, network timeout, HTTP 429 and terminal error. Do not expose token. A Telegram client being configured is not the same as a successful delivery. Show the last actual delivery time from a delivery log.

### 7.4 P4 acceptance

- Provider/model CRUD persists in the configured store.
- Provider/model tests return verified outcomes.
- AI job can complete and publish a valid briefing using a configured real provider or be explicitly marked `BLOCKED` when key access is unavailable.
- Telegram test sends and verifies a response only when user configuration is present; otherwise UI accurately shows not configured.

---

## 8. Phase P5 — Security, dependency and API hardening

**Priority:** Required before public/remote exposure; security advisory also blocks a release candidate until resolved or formally reviewed.

### 8.1 Dependency audit

- Run `cargo tree -i cookie@0.18.2` and identify which crate introduces it.
- Upgrade to a patched `cookie` version compatible with the dependency graph (the audited advisory identified `0.18.3` as fixed) or move to a maintained compatible dependency chain.
- Run workspace tests, release build, API tests and platform-specific checks after upgrade.
- Review all warnings from the current RustSec report: `chrono`, `chrono-tz`, `fxhash`, `paste`, `proc-macro-error`, `glib`, `rand`.
- For each warning document dependency path, affected APIs/platforms, actual use, remediation option and whether it blocks release.
- Prefer a small, tested update over a blind lockfile refresh.
- Do not suppress with `ignore`, metadata overrides, audit allow-list or downgraded policy unless the owner explicitly approves a documented, time-limited exception.

### 8.2 Local auth versus TM Hub auth

For the local MVP:

- Keep local auth explicitly marked `local-development` / `local-operator`.
- Generate or document per-installation random bearer tokens instead of shipping a shared reusable token as the release default.
- Do not log tokens or include them in process command line arguments.
- Bind Management API to loopback only.
- Require separate user and Agent credentials.
- Keep exact capability checks for API routes.

For remote or production deployment (deferred until a separate phase):

- Implement Hub JWT/JWKS verification and session/capability mapping according to the actual `tm-hub` contract.
- Map Hub roles/grants to canonical `trading.*` capabilities.
- Add revocable per-installation Agent identity/credential, least-privilege Agent scope and rotation/revocation.
- Ensure no production API uses the fixed local token path or grants all capabilities by default.
- Add owner/tenant isolation tests for every read/write endpoint.

Do not claim TM Hub integration until actual token verification and contract tests pass.

### 8.3 API/secret safety

- Keep API bound to loopback in local mode.
- Do not add wildcard CORS or expose Management API publicly as part of this local stabilization phase.
- Redact MongoDB URI user/password, provider API keys, Telegram bot token, bearer tokens and secret refs from logs, errors, support bundles and diagnostics.
- Do not place secret values in Dioxus state if a boolean/presence flag or masked display is sufficient.
- Validate URL schemes and deny credentials in URLs where current provider rules require it.
- Preserve bounded timeouts, request/body limits and concurrency.
- API errors should expose sanitized error codes/details, not raw dependency errors containing secrets.

---

## 9. Phase P6 — Documentation and configuration reference repair

Update documentation from source-of-truth code after implementation, not before. Technical docs are in English.

Required files:

1. `README.md`
   - Accurate product boundary.
   - Current status with implemented vs verified distinction.
   - Canonical Dev and Windows Release startup flows.
   - Supported data providers and limitations.
   - Link to config, service catalog, doctor, dashboard docs and troubleshooting.
2. `.env.example`
   - All runtime variables actually read by current code and launchers.
   - Correct canonical names, defaults, required/optional state and no real secrets.
3. `docs/configuration/overview.md`
   - Configuration precedence, process ownership and environment forwarding.
4. `docs/configuration/environment-variables.md`
   - Exhaustive variable reference derived from source; remove unsupported aliases/old variable names or document explicit compatibility mapping.
5. `docs/configuration/local-windows-setup.md`
   - Prerequisites, MongoDB, `.env`, dev start, release start, status, stop, logs, doctor, backup and troubleshooting.
6. `docs/operations/service-catalog.md`
   - Correct Worker registry, startup, Agent/API integration, readiness, environment variables and service-specific limitations.
7. `docs/operations/runbooks.md`
   - Start/stop/restart/recover/retry-blocked/backup/restore/support bundle/service diagnostics.
8. `docs/operations/service-startup-troubleshooting.md`
   - Exact diagnosis tree by API, MongoDB, Agent, worker registry, worker spawn, provider, AI and Telegram.
9. `docs/desktop/unified-dashboard.md`
   - Current information architecture, exact data meanings, freshness rules and Modal/Slideover/Dropdown standard.
10. `docs/architecture/system-architecture.md`
    - Actual current processes, data path, API routes, process ownership, and deferred items.
11. `docs/deployment/desktop-windows.md`
    - The one canonical Windows package and launcher.
12. `docs/deployment/cross-platform-build.md`
    - Do not state a platform runtime has been verified just because it compiles.
13. `docs/TM-TRADING-RUST-MASTER-ROADMAP.md`
    - Update completed phases only when corresponding acceptance tests have passed.
14. `docs/api/openapi.yaml`
    - Regenerate and commit with contract changes.

Add a generated/source-audited environment reference test or script that finds environment reads and checks that each has a documentation entry and correct worker-forwarding path. If full static extraction is not reliable for Rust macros/dynamic prefixes, maintain a typed registry/table and validate it with tests.

### Documentation truth rules

- Use `IMPLEMENTED` only when source exists.
- Use `TESTED` only when test ran successfully.
- Use `RUNTIME VERIFIED` only after an actual runtime test.
- Use `RELEASE VERIFIED` only after a clean package smoke test on target OS.
- Use `BLOCKED` when a real credential/account/provider is unavailable.
- Add verification date and commit SHA to status documents.
- Do not retain stale statements such as “Agent not connected to API” after implementation changes.

---

## 10. Phase P7 — Test strategy and release acceptance

A successful Rust workspace build alone is not a release criterion.

### 10.1 Static/workspace checks

Run:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo run -p tm-trading-contracts --example generate_openapi
git diff --exit-code -- docs/api/openapi.yaml
```

Run RustSec/dependency audit and secret scanning. Report exact advisory disposition. Do not mark the release pipeline green while a critical advisory remains unresolved under the configured policy.

### 10.2 API and repository tests

Add/maintain tests for:

- API liveness vs readiness.
- Auth user vs Agent credential and capability enforcement.
- Agent heartbeat and ownership.
- Disabled/unregistered vs registered service inventory.
- Operation idempotency, expiration, lease, fencing and terminal state.
- True Dashboard Summary counts, timestamps, error states and owner scope.
- Candle count/last candle and closed-candle-only semantics.
- Research owner scope and event count/time.
- News all-time/recent count and published-vs-ingested timestamp.
- AI job and briefing true counts/status.
- Notification true delivery/last-success timestamp.
- Backup/restore integrity and no secret leakage.

MongoDB live tests must use an isolated throwaway database or disposable local replica set, not the user's normal application database. Do not drop or mutate a named user database during automated tests.

### 10.3 Agent/worker lifecycle tests

Test each service definition:

- Disabled flag => `DISABLED`/not registered, no spawn attempt.
- Enabled flag + missing binary => actionable spawn failure.
- Enabled + required config absent => deterministic sanitized configuration failure.
- Enabled + MongoDB/provider unavailable => `DEGRADED` or `FAILED` according to explicit readiness policy.
- Successful worker handshake and capability probe.
- Successful real cycle.
- Heartbeat becomes stale.
- Crash restart and bounded restart budget.
- Deterministic failure quarantine.
- Explicit operator retry after fixing config.
- Persisted desired `STOPPED` remains stopped after Agent restart.
- Agent shutdown drains worker; Desktop close does not stop Agent.
- Worker env isolation: each worker gets only allowed values.

### 10.4 Windows package smoke test

Must run on Windows x64; a Linux CI compile does not prove this.

Test sequence:

1. Build release binaries.
2. Generate package archive.
3. Verify every expected binary and script exists in archive.
4. Extract to a path containing spaces, e.g. `C:\TM Trading Test\release`.
5. Create a test `.env` with valid dummy local tokens and disposable MongoDB URI.
6. Run `doctor` and verify expected missing prerequisites are reported correctly.
7. Start a disposable/local test MongoDB replica-set service as required by transaction tests.
8. Run `start-all-services.cmd`.
9. Verify API `GET /api/v1/health` returns HTTP 200 with durable MongoDB store.
10. Verify Agent heartbeat is visible and all enabled worker definitions are reported.
11. Verify enabled worker processes and readiness states; disabled services must remain disabled, not failed.
12. Verify market collection writes at least one valid closed candle using a public endpoint or deterministic test provider, and its real timestamp is visible.
13. Verify Research Worker generates a research event from stored candles where fixture/provider input supports one. A “no signal” outcome is not automatically failure; the worker must show a successful completed scan and correct zero-event count.
14. Verify News Worker can read an enabled test feed or reports a clear blocked reason.
15. Verify AI path with a test provider/mock in CI and an actual user key only when supplied; no key means `BLOCKED`, not fake success.
16. Verify Telegram test only if user has explicitly configured credentials/destination; otherwise show not configured.
17. Close Desktop and verify Agent/workers remain alive.
18. Request graceful stop and verify Agent drains workers before API exits.
19. Confirm Agent state checkpoint is preserved across restart.
20. Review logs/support bundle for secret redaction.

Do not use live trading/private exchange endpoints or any order-related action. Public market data only.

### 10.5 UX acceptance checks

- Main dashboard shows meaningful data with timestamps and source labels.
- Empty database shows honest empty states, not placeholder values.
- One panel failure does not blank other panels.
- All numbers distinguish current, stale, unknown, and unavailable.
- Dropdown actions actually perform the named action.
- Modal save/cancel/validation works.
- Slideover details preserve loading/errors and can close predictably.
- Control Center state refreshes after operations complete.
- UI never displays raw tokens or database credentials.

### 10.6 Final release gate

The release can be called **Local Windows MVP Ready** only when all of the following pass:

- [ ] Workspace format, Clippy, tests, release build and OpenAPI drift check.
- [ ] Dashboard summary has no fabricated values and has dedicated tests.
- [ ] All configured/disabled worker states are correctly represented.
- [ ] Market → MongoDB → Research → API → Desktop works using real public market data or an explicit deterministic integration fixture.
- [ ] News, AI and Telegram show verified state or honest blocked/not-configured state.
- [ ] Windows package contains all expected binaries/scripts/config template.
- [ ] Windows start, health wait, Agent heartbeat, status, Desktop independence and graceful stop pass.
- [ ] Agent checkpoint and MongoDB data are preserved.
- [ ] RustSec advisory is remediated or release is explicitly blocked by owner-approved exception.
- [ ] Secret scan passes.
- [ ] README, env reference, service catalog, runbooks and deployment guide match source.
- [ ] Final report includes exact commit SHA, test commands/results, runtime evidence and unresolved limitations.

---

## 11. Suggested implementation and commit order

Do not change all layers at once. Use this order:

| Commit | Scope | Exit condition |
|---|---|---|
| 1. `docs(audit): record current runtime and config baseline` | Record checked SHA, scripts/config inventory, worker inventory, existing failures | Baseline report added; no code changed yet |
| 2. `fix(config): unify env names and runtime config loading` | Canonical `.env.example`, robust loader, consistent variable names, `dev.ps1` | Config unit/script tests pass; no user config overwritten |
| 3. `fix(agent): preserve state and expose service inventory` | Remove automatic state deletion; add registry inventory and blocked reason status | Agent lifecycle tests pass; persisted STOPPED/retry state preserved — **Status: COMPLETED (2026-12-13)** |
| 4. `fix(launcher): start and stop Windows stack reliably` | Canonical package entry, API HTTP readiness, Agent heartbeat wait, Desktop launch, graceful stop/status | Windows smoke test passes |
| 5. `fix(dashboard): remove synthetic summary metrics` | Real aggregate/count/timestamps, owner scope, error/partial status | Summary API tests prove metric correctness — **Status: COMPLETED (2026-12-16)** (`db437ae`, `e60a45b`) |
| 6. `feat(doctor): add local runtime preflight diagnostics` | `doctor.ps1`, service inventory and logs | Doctor tests and actual local diagnostic run pass |
| 7. `refactor(desktop): consume truthful dashboard summary` | Use aggregate summary for KPIs; bounded tiered polling | Desktop tests/manual smoke show correct metrics and freshness — **Status: COMPLETED (2026-12-16)** (`e60a45b`) |
| 8. `feat(desktop): complete watchlist and signal center panels` | Full watchlist and research event list on main page | UX acceptance passes — **Status: COMPLETED (2026-12-16)** (`e60a45b`) |
| 9. `feat(desktop): surface news and AI briefing lists` | Full visible lists, detail overlays | UX/data provenance checks pass — **Status: COMPLETED (2026-12-16)** (`e60a45b`) |
| 10. `refactor(desktop): unify control center overlays` | One Control Center Slideover and contextual dropdown/modal actions | Overlay/keyboard/dirty-form tests pass |
| 11. `fix(ai,notifications): verify provider and telegram workflows` | E2E AI and Telegram states | Tests pass or external dependencies marked BLOCKED — **Status: COMPLETED (2026-12-16)** (`f5f83e2`); live provider and Telegram delivery smoke tests remain BLOCKED without real credentials |
| 12. `fix(security): remediate dependency audit` | Fix cookie advisory and classify transitive warnings | RustSec/secret scan result documented; no silent suppression — **Status: COMPLETED (2026-12-16)** (`6d18f21`); local `cargo audit` re-run NOT RUN because `cargo-audit` is not installed |
| 13. `docs: align operations and deployment guides with runtime` | All docs/env reference updated | Docs/source consistency checks pass — **Status: COMPLETED (2026-12-16)**; `scripts/check-env-reference.ps1` added and passed |
| 14. `test(release): add Windows package smoke verification` | Package archive tests/CI/manual run | Local Windows MVP Ready gate reached or explicit blockers reported — **Status: PARTIAL (2026-12-17)**; static checks, packaging, doctor checks and full Windows package runtime smoke (disposable MongoDB, API health, Agent heartbeat, workers, Desktop independence, graceful Agent/API stop, checkpoint preservation) passed in `docs/audits/p7-release-acceptance-2026-12-17.md`; Agent and API now exit gracefully via loopback control channels; remaining blockers are `cargo audit` re-run NOT RUN, MongoDB integration tests NOT RUN, live AI/Telegram BLOCKED, and Desktop window-close fallback to forced termination |

The agent can split a commit further if reviewability improves. Do not bundle P0 launcher changes with Dashboard redesign.

---

## 12. Required deliverables

The coding agent must produce these artifacts in the repository:

### Code and runtime

- One canonical `.env` loading/config validation implementation.
- Corrected `scripts/dev.ps1`.
- One canonical packaging entry point with a tested Windows x64 package.
- `start-all-services.cmd`, `stop-all-services.cmd`, `status-services.cmd`, and `doctor.ps1` (or equivalent wrappers around one implementation).
- Stable Agent state directory and safe recovery/retry action.
- Explicit Agent service registry/inventory/status in API/UI.
- Correct Dashboard Summary repository aggregates and DTO contract.
- Full visible Watchlist, Signal Center, News and AI Briefing panels.
- Unified Control Center Slideover with Modal/Dropdown interactions.
- Tests for metrics, launcher/config, Agent lifecycle, and end-to-end data flow.

### Documentation

- Updated `README.md`.
- Updated `.env.example`.
- Updated `docs/configuration/overview.md`.
- Updated `docs/configuration/environment-variables.md`.
- Updated `docs/configuration/local-windows-setup.md`.
- Updated `docs/operations/service-catalog.md`.
- Updated `docs/operations/runbooks.md`.
- Updated `docs/operations/service-startup-troubleshooting.md`.
- Updated `docs/desktop/unified-dashboard.md`.
- Updated `docs/architecture/system-architecture.md`.
- Updated `docs/deployment/desktop-windows.md` and cross-platform build guide as appropriate.
- Updated `docs/api/openapi.yaml` after DTO/API changes.
- A new current audit/implementation report with checked commit SHA and exact verification evidence.

### Final implementation report format

The final report must include:

1. Starting and ending commit SHA.
2. Changed files grouped by phase.
3. Root cause(s) of the 3/6 or any service readiness issue, with evidence.
4. Startup process order and exact launcher commands.
5. Environment variables added/removed/renamed and migration notes.
6. Dashboard Summary before/after metric semantics.
7. Worker registered/enabled/running/ready counts and per-worker states.
8. Test commands/results with `PASS` / `FAIL` / `NOT RUN` / `BLOCKED` / `SKIPPED`.
9. Whether a Windows x64 package was actually extracted and smoke-tested.
10. Whether MongoDB, public providers, AI provider and Telegram were actually tested, and which credentials were absent.
11. Security advisory disposition and remaining warnings.
12. Known limitations and the exact next action for each.
13. Confirmation that no user MongoDB data or Agent state was deleted.

---

## 13. Exact files to inspect first

Start from these paths, but search the full repository for all relevant consumers before changing behavior:

### Runtime / startup

- `scripts/dev.ps1`
- `scripts/package.ps1`
- `scripts/package-desktop-windows.ps1`
- `scripts/dev.sh`
- `scripts/package.sh`
- `start-all-services.cmd`
- `.env.example`
- `apps/management-api/src/main.rs`
- `apps/management-api/src/lib.rs`
- `apps/agent/src/main.rs`
- `apps/agent/src/lib.rs`
- `apps/agent/src/state.rs`
- `crates/supervisor-core/src/lib.rs`

### Dashboard / API / data truth

- `apps/desktop/src/main.rs`
- `apps/desktop/src/dropdown.rs`
- `apps/desktop/src/modal.rs`
- `apps/desktop/src/slideover.rs`
- `apps/desktop/src/system_diagnostics.rs`
- `apps/management-api/src/system.rs`
- `apps/management-api/src/market.rs`
- `apps/management-api/src/research.rs`
- `apps/management-api/src/news.rs`
- `apps/management-api/src/ai_briefings.rs`
- `apps/management-api/src/ai_jobs.rs`
- `apps/management-api/src/notifications.rs`
- `crates/contracts/src/dashboard.rs`
- `crates/storage/src/repository.rs`
- `crates/storage/src/mongo_candles.rs`
- `crates/storage/src/mongo_research_events.rs`
- `crates/storage/src/mongo_news_items.rs`
- `crates/storage/src/mongo_ai_jobs.rs`
- `crates/storage/src/mongo_ai_briefings.rs`
- `crates/storage/src/mongo_notifications.rs`
- `crates/api-client/src/lib.rs`

### Workers / providers

- `workers/market-worker/src/lib.rs`
- `workers/research-worker/src/lib.rs`
- `workers/news-worker/src/lib.rs`
- `workers/ai-worker/src/lib.rs`
- `workers/notification-worker/src/lib.rs`
- `crates/market-providers/src/*`
- `crates/news-providers/src/*`
- `crates/ai-providers/src/*`
- `crates/telegram-client/src/lib.rs`

### Tests / CI / docs

- `apps/management-api/tests/api.rs`
- `crates/storage/tests/*`
- `workers/sample-worker/tests/*`
- `.github/workflows/ci.yml`
- `Cargo.toml` / `Cargo.lock`
- `AGENTS.md`
- `README.md`
- `docs/TM-TRADING-RUST-MASTER-ROADMAP.md`
- `docs/architecture/system-architecture.md`
- `docs/operations/service-catalog.md`
- `docs/operations/runbooks.md`
- `docs/configuration/*`
- `docs/desktop/unified-dashboard.md`
- `docs/deployment/*`

---

## 14. Reference links from the audit

- Repository: https://github.com/tuanmjnh/tm-trading-rust
- Audited commit: https://github.com/tuanmjnh/tm-trading-rust/commit/c187a1b3bf4a2bab1ed7a26adbb4ce1f9cf730f8
- CI run: https://github.com/tuanmjnh/tm-trading-rust/actions/runs/45924506865
- Master roadmap: https://github.com/tuanmjnh/tm-trading-rust/blob/main/docs/TM-TRADING-RUST-MASTER-ROADMAP.md
- Service catalog: https://github.com/tuanmjnh/tm-trading-rust/blob/main/docs/operations/service-catalog.md
- Windows setup: https://github.com/tuanmjnh/tm-trading-rust/blob/main/docs/configuration/local-windows-setup.md
- Environment reference: https://github.com/tuanmjnh/tm-trading-rust/blob/main/docs/configuration/environment-variables.md
- Desktop V5.0 product reference (legacy repository): https://github.com/tuanmjnh/tm-trading/blob/main/docs/web-app/tm-trading-central-dashboard-v5.0.md
- Legacy repository README: https://github.com/tuanmjnh/tm-trading/blob/main/README.md

---

## 15. Final instruction

The target is not “more modules” or “more KPI cards”. The target is a dependable local Windows application that starts correctly, reports the actual state of every configured service, stores real market/research/news/AI/notification data, and displays those real facts in one useful Dashboard.

**Do not call the work complete because the Rust workspace builds.** The work is complete only when the packaged Windows runtime starts API + Agent + enabled workers, the Desktop connects, the dashboard shows real sourced values with truthful freshness, shutdown is graceful, the user’s data and Agent state are preserved, and the tests and documentation prove those behaviors.
