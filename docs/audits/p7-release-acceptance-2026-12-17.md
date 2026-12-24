# P7 Release Acceptance Report — 2026-12-17

> **Historical note (2026-12-22):** This report records the P0–P7 verification run on the earlier Dioxus desktop. The current desktop is native GPUI 0.3 via `gpui-kit` 1.1.0; see `docs/desktop/unified-dashboard.md`.

This report records the verification run for the P0–P7 upgrade plan. Results use the labels
`PASS`, `FAIL`, `BLOCKED`, `NOT RUN` and `SKIPPED`. Only observed results are marked `PASS`.

## Scope and commits

Verified on branch `main` at commit `54fb00f` (before this report commit). Commits in the
upgrade series:

| Phase | Commit | Summary |
|---|---|---|
| P0 | `9b778be` | Deterministic startup, operator retry, launch readiness |
| P1 | `043d291` | Expose clear retry block action for blocked workers |
| P2 | `db437ae` | Replace synthetic summary metrics with real aggregates |
| P3 | `e60a45b` | Surface watchlist and full dashboard panels with summary KPIs |
| P4 | `f5f83e2` | Honest provider capability fields, AI/Telegram mock tests, model search |
| P5 | `6d18f21` | Upgrade `cookie` to 0.18.4 and document dependency audit |
| P6 | `54fb00f` | Align operations docs with runtime and add env reference check |

Earlier commits `a3df65c`, `0bbae76` and `a1ee10f` cover the config and agent baseline slices.

## Static and workspace checks

| Check | Command | Result |
|---|---|---|
| Formatting | `cargo fmt --all --check` | PASS |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| Tests | `cargo test --workspace --locked` | PASS |
| Release build | `cargo build --workspace --release --locked` | PASS |
| OpenAPI generation | `cargo run -q -p tm-trading-contracts --example generate_openapi` | PASS |
| OpenAPI drift | `git diff --exit-code -- docs/api/openapi.yaml` | PASS |
| Env reference | `powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/check-env-reference.ps1` | PASS (78 source names, 74 documented names, test-only fixtures ignored) |

## Windows package checks

| Check | Command | Result |
|---|---|---|
| Archive build | `powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -SkipBuild` | PASS |
| Archive contents | Zip listing of `dist/tm-trading-windows-x64-v0.1.0.zip` | PASS — 9 binaries, 5 `.cmd` wrappers, 12 `.ps1`/`.sh` scripts, 6 `scripts/lib` files, `.env.example`, `README.txt`, `data/agent/` |
| Checksum file | `dist/tm-trading-windows-x64-v0.1.0.zip.sha256` | PASS — SHA-256 `B31BCC4EB0600057258BFE5C77034291904D2266D536A8A7C2BAFD89081A9627` |
| Extract to path with spaces | Extracted to `%TEMP%\TM Trading Test\release` | PASS |
| Doctor on extracted package | `scripts\doctor.ps1 -Detailed` with dummy tokens and `TM_TRADING_STORE=memory` | PASS as expected — config, WebView2 and binary inventory passed; API liveness/readiness reported `FAIL` because no API was started; agent/workers reported `WARN`; exit code 1 |

The extracted test folder was deleted after the check.

## Windows package runtime smoke test

Run on 2026-12-17 against the rebuilt package archive
`dist/tm-trading-windows-x64-v0.1.0.zip` (SHA-256
`8EE72638882DBEC97FD626AC90FEA5073FCC8680551E27CA51BACDCDF431BAD5`), extracted to
`%TEMP%\TM Trading Test\release`. A disposable single-node MongoDB replica set (`rs0`) was
started on `127.0.0.1:27018` with a temporary data directory. The user's MongoDB service on
`127.0.0.1:27017` was not touched. The throwaway database, data directory and extracted
folder were deleted afterwards.

| Check | Result |
|---|---|
| `start-all-services.cmd` | PASS — preflight passed, API HTTP 200, Host Agent started, 6 of 6 requested services reported `RUNNING`/`READY`, Desktop launched |
| API `GET /api/v1/health` | PASS — HTTP 200, durable MongoDB store (`tm-trading-smoke2`) |
| Agent heartbeat and service snapshots | PASS — `ai-worker`, `market-worker`, `news-worker`, `notification-worker`, `research-worker`, `sample-worker` all `RUNNING`, `READY`, `process_alive=true`, `retry_blocked=false` |
| Worker processes | PASS — 6 worker executables running from the extracted package |
| Desktop Control Center | PASS — process running, window title `TM Trading Control Center`, responding |
| Market worker | PASS — closed 1m candles for `BTCUSDT` and `ETHUSDT` stored from `binance` with real open/close timestamps; dashboard showed advancing `last_candle_at` |
| Research worker | PASS — `READY` requires a successful non-skipped scan; research events count was 0 with no signal (valid outcome) |
| News worker | PASS — CoinDesk RSS source healthy, 25 items ingested from the live public feed |
| AI worker | PASS as honest empty state — no provider API keys configured, 0 jobs and 0 briefings; live provider call remains BLOCKED |
| Telegram / notification worker | PASS as honest blocked state — outbox items failed with `telegram client or chat ID not configured`; `telegram_configured=false` |
| Desktop close independence | PASS — closing Desktop left Agent, API and all 6 workers running; `/api/v1/health` still HTTP 200 and 6/6 `READY` |
| `stop-all-services.cmd` order | PASS — Desktop stopped first, then Host Agent, worker processes exited, then Management API; 0 `tm-trading-*` processes remained |
| Agent checkpoint preserved | PASS — `data/agent/agent-state.json` remained after stop with schema 1, agent `local-agent`, 6 services `desired=RUNNING`, `observed=RUNNING`, `readiness=READY`, `restartCount=0`, `retryBlocked=false`; restart brought all 6 services back `READY` |
| MongoDB data preserved | PASS — candle and news collections survived stop/restart and continued growing |
| Graceful Agent/API shutdown signal | PASS in follow-up run — the original run fell back to forced termination for hidden-console Agent/API; after adding the loopback control channels, `stop-all-services.cmd` reported both `exited gracefully` (see the follow-up run below) |

### Defect found and fixed during the smoke test

The first run of the packaged `stop-all-services.cmd` reported the Host Agent and Management
API as not running and matched all processes as workers. Cause: in Windows PowerShell 5.1 a
single `CimInstance` has no `Count` property, so `Where-Object` role filters that returned
one process looked empty. `scripts/stop-all-services.ps1`, `scripts/status-services.ps1` and
`scripts/doctor.ps1` now wrap those filter results in `@(...)`. The archive was rebuilt and
the full smoke sequence above was repeated successfully.

### Graceful stop verification after the control-channel fix

The Agent now publishes an ephemeral loopback shutdown endpoint in
`data/agent/agent-control.json` with a per-process bearer token, and the Management API
exposes authenticated `POST /api/v1/system/shutdown` requiring
`trading.service.control`. `stop-all-services.ps1` requests Agent shutdown through the
Agent endpoint, waits for the Agent to drain workers, confirms workers exited, and only then
requests API shutdown through the API endpoint.

Run on 2026-12-17 against rebuilt package
`dist/tm-trading-windows-x64-v0.1.0.zip` (SHA-256
`C06F498466CCBE562C0C5C188D5998729737416E29AFE958DD25DF965A91647A`), extracted to
`%TEMP%\tm-stop-test\release`, with disposable MongoDB `tm-trading-smoke3` on
`127.0.0.1:27018`. The temporary folder and disposable MongoDB were removed afterwards.

| Check | Result |
|---|---|
| `start-all-services.cmd` | PASS — preflight passed, API HTTP 200, 6 of 6 services `RUNNING`/`READY`, Desktop launched |
| `stop-all-services.cmd` order | PASS — Desktop stopped first (forced fallback after 10 s, unchanged), Host Agent exited gracefully via control channel, workers exited cleanly before API stop, then Management API exited gracefully via `POST /api/v1/system/shutdown`; 0 `tm-trading-*` processes remained |
| Agent checkpoint preserved | PASS — `data/agent/agent-state.json` schema 1, agent `local-agent`, 6 services `desired=RUNNING`, `observed=STOPPED`, `readiness=NOT_READY`, `lastExitCode=0`, `restartCount=0`, `retryBlocked=false`; `agent-control.json` removed on clean exit |
| MongoDB data preserved | PASS — 48 candles and 25 news items remained in `tm-trading-smoke3` after stop |

Targeted checks: `cargo test -p tm-trading-management-api --test api shutdown_endpoint_requires_user_control_and_notifies_the_server` PASS;
`cargo test -p tm-trading-agent --lib` PASS (38 tests);
`cargo clippy -p tm-trading-agent -p tm-trading-management-api --all-targets -- -D warnings` PASS;
PowerShell syntax parse of `runtime.ps1` and `stop-all-services.ps1` PASS.

## Dependency and secret checks

| Check | Result |
|---|---|
| `cookie` advisory `RUSTSEC-2026-0594` | PASS — upgraded to 0.18.4 in `6d18f21`; see `docs/audits/dependency-audit-2026-12-16.md` |
| `cargo audit` re-run | NOT RUN — `cargo-audit` is not installed on this machine; CI must confirm |
| Secret scan of tracked files | NOT RUN — no scanner run in this session; no secret values were added to tracked files |

## Limitations and blocked checks

| Check | Status | Reason |
|---|---|---|
| Live AI provider requests | BLOCKED | No real provider API key supplied; adapter tests use mock servers and a missing-key resolver test. |
| Live Telegram delivery | BLOCKED | No real bot token or chat id supplied; Telegram client tests use a local mock server. |
| MongoDB integration tests | NOT RUN | `TM_TRADING_TEST_MONGODB_URI` is unset; a disposable database or replica set is required. The smoke test used a disposable MongoDB replica set but did not run the Rust integration test suite against it. |
| Full packaged runtime smoke | PASS with limitation | Executed on 2026-12-17; see the runtime smoke tables above. Agent and API now exit gracefully through loopback control channels; the Desktop window-close request still falls back to forced termination after 10 s. |
| RustSec advisory re-scan | NOT RUN | `cargo-audit` not installed locally. |

The release gate is therefore **not** declared Local Windows MVP Ready: runtime smoke, health,
worker readiness, Desktop independence, graceful Agent/API stop, checkpoint preservation and
MongoDB data persistence passed, but `cargo audit` has not been re-run, MongoDB integration
tests were not run, live AI provider/Telegram checks remain blocked without credentials, and
the Desktop window-close request still falls back to forced termination after 10 s.
