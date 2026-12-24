# P0 Baseline Audit — Runtime, Configuration, and Launcher

> **Historical note (2026-12-22):** This baseline predates the native GPUI desktop migration. The current desktop is GPUI 0.3 via `gpui-kit` 1.1.0 with no WebView2 dependency.

Audited commit: `c187a1b3bf4a2bab1ed7a26adbb4ce1f9cf730f8` (`main`, 2026-11-27 08:46:37 +0700)
Working branch: `feat/p0-deterministic-startup`
Audit date: 2026-12-11
Source brief: `docs/TM-TRADING-RUST-UPGRADE-IMPLEMENTATION-BRIEF-2026-12-07.md`

This is a read-only baseline. No source, configuration, data, or Agent state was modified in this
commit. It records what the repository actually does today so every later P0 commit has a
comparable "before" state.

## 1. Toolchain and workspace inventory

| Item | Value |
|---|---|
| `cargo --version` | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| `rustc --version` | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| Workspace members | 3 apps, 13 crates, 6 workers |
| `rust-version` | `1.99.1` |
| Lints | `unsafe_code = "forbid"`, `dbg_macro`/`todo`/`unimplemented` denied |

Apps: `agent`, `desktop`, `management-api`.
Crates: `agent-protocol`, `ai-providers`, `api-client`, `config`, `contracts`, `domain`,
`market-providers`, `news-providers`, `observability`, `research-engine`, `storage`,
`supervisor-core`, `telegram-client`.
Workers: `ai-worker`, `market-worker`, `news-worker`, `notification-worker`,
`research-worker`, `sample-worker`.

## 2. Verification baseline (run at the audited SHA)

| Command | Result |
|---|---|
| `cargo fmt --all --check` | PASS (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (exit 0, 2m 07s) |
| `cargo test --workspace` | PASS (exit 0, see §9) |
| `cargo build --workspace --release` | NOT RUN |
| Packaged Windows runtime smoke test | NOT RUN |

A green `clippy`/`fmt` result is not evidence the runtime starts. §15 of the brief is explicit
about that, and §5 below shows why.

## 3. Launcher and packaging inventory

| Path | Role | Findings |
|---|---|---|
| `scripts/dev.ps1` | Windows dev launcher | Deletes Agent state on every start (§5.1); TCP-only readiness (§5.2); hard-coded `8787` literals (§5.3); `Stop-Process -Force` shutdown (§5.4) |
| `scripts/dev.sh` | POSIX dev launcher | Parallel implementation, hard-coded env values, no readiness probe at all |
| `scripts/package.ps1` | Cross-platform packager | Writes `TM_TRADING_AGENT_API_TOKEN` (§4), a reduced env template, start script that does not launch the Agent |
| `scripts/package.sh` | POSIX packager | Same `TM_TRADING_AGENT_API_TOKEN` defect |
| `scripts/package-desktop-windows.ps1` | Windows x64 packager | Legacy name retained; now delegates to canonical `scripts/package.ps1` and generates no inline launchers (fixed in commit 2) |
| `start-all-services.cmd` | Repo-root launcher | `.env` parse is naive (§5.5); fixed `timeout /t 2` instead of readiness wait; no status or stop counterpart at repo root |
| `scripts/clean.ps1`, `scripts/clean.sh` | Cleanup | Not audited in P0 scope |

There is no `doctor.ps1`, no `status-services.cmd`, and no single canonical implementation that
the launchers and the package scripts share.

## 4. Configuration variable divergence

No `.env` loader exists in Rust source: a repository-wide search for `dotenv`, `dotenvy`,
`load_env`, and `from_env_file` returns zero matches in `*.rs` and `*.toml`. Every binary reads
`std::env::var` directly. `.env` is therefore only meaningful to the shell/`.cmd` launchers, and
each launcher parses it differently.

`crates/config` (`AppConfig`, `ApiConfig`, `DatabaseConfig`, `HubConfig`) is a dependency of
`apps/agent`, `apps/management-api`, and `apps/desktop`, but none of them construct `AppConfig`.
All three import only `tm_trading_config::LogFormat`. No worker depends on `tm-trading-config`
at all. `AppConfig` is currently dead weight relative to the running binaries.

Consequence: `AppConfig` defines a variable vocabulary the runtime does not use.

| `crates/config/src/config.rs` reads | Actual runtime reads | Status |
|---|---|---|
| `TM_API_BIND` (default `127.0.0.1:4101`) | `apps/management-api/src/main.rs:36` reads `TM_TRADING_API_BIND` (default `127.0.0.1:8787`) | Divergent name **and** divergent default port |
| `TM_MANAGEMENT_API_BIND` (in `.env.example:14`) | No Rust source reads it | Unconsumed template key |
| `TM_LOG_FORMAT` | `apps/*/main.rs` via `LogFormat::from_env()` | Live |
| `TM_TRADING_LOG_FORMAT` (7 sites, set by `dev.ps1:71`) | Not read by `LogFormat::from_env()` | Set but ineffective |
| `TM_ENVIRONMENT`, `TM_DEPLOYMENT_MODE`, `TM_API_PREFIX`, `TM_DATABASE_URI`, `TM_DATABASE_NAME`, `TM_HUB_URL` | `TM_DATABASE_URI`/`TM_DATABASE_NAME`/`TM_ENVIRONMENT` are read directly in `main.rs`/`stores()`; the rest only via unused `AppConfig` | Split |

Token-name defect (the concrete breakage):

| Emitter | Variable it writes | Consumer expects |
|---|---|---|
| `scripts/package.ps1:131` | `TM_TRADING_AGENT_API_TOKEN` | `apps/management-api/src/main.rs:45` and `apps/agent/src/main.rs:113` read `TM_TRADING_AGENT_TOKEN` |
| `scripts/package.sh:127` | `TM_TRADING_AGENT_API_TOKEN` | same |
| `.env.example:22` | `TM_TRADING_AGENT_API_TOKEN` alongside `TM_TRADING_AGENT_TOKEN` | `TM_TRADING_AGENT_API_TOKEN` has no consumer in Rust |

A packaged install from `package.ps1`/`package.sh` therefore starts with the Agent token unset.
`required_env("TM_TRADING_AGENT_TOKEN")` fails and the management API exits. This is a
standalone cause of a 3/6-style service readiness failure that is independent of MongoDB.

Duplicate/alias families present in the template, all with real consumers or none:

- Telegram: `TM_TRADING_TELEGRAM_*` (live) vs `TM_TELEGRAM_*` (alias, `.env.example:157-158`).
- Logging: `TM_LOG_FORMAT` (live) vs `TM_TRADING_LOG_FORMAT` (dead).
- Agent id: `TM_TRADING_AGENT_ID` (live) vs `TM_AGENT_ID` (only in unused `AppConfig`).
- Agent state dir: `TM_AGENT_STATE_DIR` (only in unused `AppConfig`) vs `--state-dir` CLI flag.
- Data dir: `TM_TRADING_DATA_DIR` vs `TM_TRADING_DESKTOP_DATA_DIR` vs `TM_WORKER_DIR`.
- AI keys: `GEMINI_API_KEY`/`OPENAI_API_KEY`/… (common names) vs `TM_TRADING_AI_*_API_KEY`
  (namespace names). Both listed in `.env.example` (§7).

Secret hygiene at baseline: `.env` exists in the working tree and is git-ignored
(`.gitignore:13`), and `AppConfig`'s `Debug` redacts `TM_DATABASE_URI` credentials. The
`local-dev-*` token literals in `.env.example`, `dev.ps1:70`, `dev.sh:15`,
`start-all-services.cmd:13-14`, `package.ps1`, and `package-desktop-windows.ps1` are placeholder
dev values, not real credentials — but the same literals are baked into release archives, which
the brief forbids.

## 5. Launcher defects that produce untruthful readiness

### 5.1 Agent state is deleted on every dev start

`scripts/dev.ps1:173-180` removes `target/debug/data/agent/agent-state.json` and its `.bak`
before starting the Agent. This is a routine startup action, so persisted STOPPED, retry
counters, and last-known service states are lost on every run. Any observed "3/6 services"
picture is regenerated from scratch rather than recovered, and restart/backoff history never
accumulates. The brief requires this automatic deletion to be removed.

### 5.2 Readiness is proven by a TCP connect, not by the API

`dev.ps1:155-164` and `package-desktop-windows.ps1` treat "port 8787 accepts a connection" as
ready. `start-all-services.cmd:19` is weaker still: a fixed `timeout /t 2`. None of them issue
`GET /api/v1/health`. A listener that bound but failed its store initialization, or a process
that exited after binding, is reported as live. The Agent has no readiness wait at all before
Desktop launch.

The port is also hard-coded (`dev.ps1:128`, `:158`, literal `http://127.0.0.1:8787` at
`dev.ps1:193` and `:202`) instead of derived from `$ApiUrl` / `TM_TRADING_API_URL`, so
`-ApiUrl` changes the client configuration without changing the readiness probe or the Agent's
`--api-url`.

### 5.3 Worker enablement is set twice and inconsistently

`dev.ps1:88-92` sets the five `TM_TRADING_*_WORKER_ENABLED` flags, then `dev.ps1:182-187` sets
them again inside the backend block. The Agent registers workers from those variables at
`apps/agent/src/main.rs:41-45`, so "enabled" is decided by shell ordering rather than by one
config source. `sample-worker` is always registered (`supervisor-core/src/lib.rs:113-115`)
regardless of any flag.

### 5.4 Shutdown is a forced kill

`dev.ps1:264-271` uses `Stop-Process -Force`, and `package-desktop-windows.ps1` uses
`taskkill /F /IM`. AGENTS.md requires Windows graceful shutdown through an explicit worker
control channel. A forced kill leaves worker leases held and terminal states unwritten, so the
next start reports states that were never observed.

### 5.5 `.env` parsing in `start-all-services.cmd` is naive

`start-all-services.cmd:7-9` splits every line on the first `=` and `set`s it. That accepts the
comment lines and blank lines in `.env.example`, does not strip inline quotes, and cannot handle
a value containing `=`. It also silently sets nothing when `.env` is absent, so the fallback
defaults in lines 12-14 are the only effective configuration.

## 6. Worker and service registry baseline

Registry constants (`crates/supervisor-core/src/lib.rs:10-15`): `sample-worker`,
`market-worker`, `research-worker`, `news-worker`, `ai-worker`, `notification-worker` — six
services, of which five are enablement-gated.

Registration is static and env-driven (`local_with_version`), which matches the AGENTS.md
requirement that workers come from a static registry. What is missing is any surfaced reason:
the API and Desktop report observed state, but a worker that was never registered because its
flag was `0` is indistinguishable from one that was registered and failed. There is no
"blocked / not registered, because `TM_TRADING_AI_WORKER_ENABLED=0`" status.

Per-worker env families live in the worker processes themselves (cycle/heartbeat/lease/claim,
source-of-truth flags, symbols, methods). No worker reads `AppConfig`; each calls
`std::env::var` directly, so a validation failure surfaces as a per-binary error message rather
than a single startup preflight result.

## 7. Dashboard truth baseline

`apps/management-api/src/system.rs:64` `dashboard_summary` mixes real aggregates with invented
ones:

| Field | Source | Truthful? |
|---|---|---|
| services total/running/ready/degraded/failed/stopped | Counts over `state.services.list()` | Yes |
| `market.tracked_symbols` | Sum over watchlists, **else hard-coded `3`** (`system.rs:110-112`) | Synthetic fallback |
| `market.total_candles` | **`100 * tracked_symbols`** (`system.rs:115`) — arithmetic, never a count query | Fabricated |
| `market.last_candle_at` | **`Some(now)`** (`system.rs:116`) — not the stored candle time | Fabricated timestamp |
| `research.total_events` | `events_24h.max(1)` (`system.rs:145`) — floor invented, and actually a 24 h window count labelled as total | Synthetic |
| `research.events_24h`, `last_event_at` | Query with `limit: 1000` / `limit: 1` | Partially truthful; `1000`-capped count, single-document lookup for the latest timestamp |
| `news.total_articles` | Equal to `articles_24h` (`system.rs:176`) | Mislabelled |
| `news.total_sources` / `active_sources` / `last_article_at` | Real list counts and a `limit: 1` lookup | Truthful, capped |

So the Market card can display candle counts and a "last candle at" time for a database that
contains zero candles. This is the synthetic-metric defect commit 5 must remove.

## 8. Product-boundary compliance at baseline

No order placement, execution path, order ticket, balance, or position control was found in the
P0-scoped files. The management API binds to loopback only and rejects a non-loopback
`TM_TRADING_API_BIND` (`main.rs:39-41`). Exactly one Host Agent owns worker processes. The API
does not spawn arbitrary processes or run continuous worker loops. `domain` is not imported by
Axum/MongoDB-facing crates in the audited paths.

Risk to carry forward: the `local-dev-*` token literals baked into `.env.example` and every
launcher end up inside release archives. That is the item commit 2 and commit 12 must resolve,
and it must be resolved by removing the literals, not by masking them in logs.

## 9. Test baseline

The complete workspace test suite (`cargo test --workspace`) ran at this SHA and passed: exit 0,
all workspace unit and integration test targets completed with zero failures. External
dependencies remain unevidenced at baseline:

| Dependency | Status |
|---|---|
| MongoDB live integration | NOT RUN — no isolated throwaway database or disposable local replica set configured |
| Public market providers | NOT RUN |
| AI provider credentials | BLOCKED — no `GEMINI_API_KEY` / `OPENAI_API_KEY` / `OPENROUTER_API_KEY` / `ANTHROPIC_API_KEY` present |
| Telegram delivery | BLOCKED — `TM_TRADING_TELEGRAM_BOT_TOKEN` and `TM_TRADING_TELEGRAM_CHAT_ID` absent |
| Packaged Windows archive | NOT RUN — no extracted package smoke test |

## 10. What must not be deleted

`target/debug/data/agent/agent-state.json` may hold the user's real Agent history today, because
the only launcher that touches it deletes it routinely. From commit 3 onward, no launcher, test,
or cleanup step may remove Agent state, and no test may target a named user MongoDB database.
`TM_TRADING_TEST_MONGODB_URI` is the existing hook for isolated test databases and must be used
that way.

## 11. Baseline defect list carried into the P0 commits

| # | Defect | Evidence | Fixed in commit |
|---|---|---|---|
| D1 | Packaged installs set `TM_TRADING_AGENT_API_TOKEN`, runtime requires `TM_TRADING_AGENT_TOKEN` | `package.ps1:131`, `package.sh:127` vs `management-api/src/main.rs:45`, `agent/src/main.rs:113` | 2 |
| D2 | No canonical `.env` loader; each launcher parses env differently or not at all | Zero `dotenv` matches; `start-all-services.cmd:7-9` | 2 |
| D3 | `AppConfig` defines a vocabulary the binaries never use; `TM_API_BIND` default `4101` vs runtime `8787` | `crates/config/src/config.rs`; `main.rs:36` | 2 |
| D4 | `dev.ps1` deletes Agent state on every start | `dev.ps1:173-180` | 3 |
| D5 | No service inventory / blocked reason exposed by Agent or API | `supervisor-core/src/lib.rs:105-115`; `system.rs:73-102` | 3 |
| D6 | Readiness proven by TCP connect or fixed sleep, never by `GET /api/v1/health` | `dev.ps1:155-164`; `start-all-services.cmd:19` | 4 |
| D7 | Forced `Stop-Process -Force` / `taskkill /F` shutdown | `dev.ps1:264-271`; `package-desktop-windows.ps1` | 4 (`dev.ps1`); 2 (packager) |
| D8 | Dashboard Market metrics are arithmetic and a wall-clock timestamp | `system.rs:110-116` | 5 |
| D9 | `research.total_events` floored to `1` and window-labelled as total | `system.rs:145` | 5 |
| D10 | No `doctor.ps1` / `status-services.cmd` preflight | File listing | 6 |
| D11 | Dev token literals shipped inside release archives | `.env.example:17,21-22`; `dev.ps1:70`; `dev.sh:15` | 2, 12 |
