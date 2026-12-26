# TM Trading Rust — Complete Environment Variables Reference

This document provides an exhaustive inventory of all environment variables supported by the TM Trading Rust system across the Management API, Host Agent, Desktop Client, and all 6 Worker services.

---

## 1. Global & Management API Settings

| Variable Name | Type | Default Value | Required | Purpose & Description |
|---|---|---|---|---|
| `TM_TRADING_API_URL` | URL | `http://127.0.0.1:8787` | No | Base URL for Desktop and Agent to communicate with Management API. |
| `TM_TRADING_API_BIND` | Host:Port | `127.0.0.1:8787` | No | Network interface and port bound by the Axum Management API server. |
| `TM_TRADING_LOCAL_API_TOKEN` | String (Secret) | None | Yes | Operator bearer token for authorized Desktop client requests. No value is checked in; the API fails with `TM_TRADING_LOCAL_API_TOKEN must be set` and never prints the value. |
| `TM_TRADING_AGENT_TOKEN` | String (Secret) | None | Yes | Shared agent secret for Host Agent heartbeat & status synchronization. Read by the Host Agent from the environment only, never the command line. |
| `TM_TRADING_LOCAL_API_SUBJECT` | String | `local-operator` | No | Local operator subject used when no Hub session is present. |
| `TM_TRADING_AGENT_ID` | String | `local-agent` | No | Agent identity recorded on service snapshots by the API. |
| `TM_TOKEN` | String (Secret) | None | No | Shared secret for TradingView alert webhook authentication. Currently read with `unwrap_or_default()`, so an unset value silently disables the webhook instead of being reported by name. |
| `TM_TRADING_LOCALE` | String (`en` \| `vi`) | `en` | No | User interface localization language for the Desktop application. Read through `Locale::from_source`, so a `.env` value applies; overrides the saved language at startup and an unrecognized value falls back to English. |
| `TM_LOG_FORMAT` | String (`compact` \| `json`) | `compact` | No | Output format for structured logs. Read by `LogFormat::from_source`; an unrecognized value fails with `InvalidLogFormat`. |
| `RUST_LOG` | String | `info` | No | Filtering directives for `tracing` and `env_logger`. |
| `TM_ENVIRONMENT` | String (`development` \| `test` \| `production`) | `development` | No | `dev` and `prod` are accepted shorthands. `staging` is **not** accepted by `Environment::parse`, although `apps/management-api/src/main.rs` still tests for it. |
| `TM_DEPLOYMENT_MODE` | String (`local` \| `remote`) | `local` | No | `local` enforces a loopback `TM_TRADING_API_BIND`. |
| `TM_API_PREFIX` | String | `/api/v1` | No | Versioned API route prefix. The name is `TM_API_PREFIX` in `crates/config`; there is no `TM_TRADING_API_PREFIX`. |
| `TM_HUB_URL` | URL | `http://127.0.0.1:4000` | No | TM Hub base URL. A non-HTTPS value is rejected in production. |
| `TM_HUB_APP_ID` | String | None | No | Application identifier presented to TM Hub. |

---

## 2. Storage & Database Configuration

| Variable Name | Type | Default Value | Required | Purpose & Description |
|---|---|---|---|---|
| `TM_DATABASE_URI` | MongoDB URI | `mongodb://127.0.0.1:27017/?tls=true` | No | MongoDB connection string. `crates/config` defaults to the TLS form; each worker defaults to `mongodb://127.0.0.1:27017`, which only connects when `TM_STORAGE_ALLOW_INSECURE_DEV` is set. |
| `TM_DATABASE_NAME` | String | `tm-trading-rust` | No | Target MongoDB database name. Validated against an allowlist of safe characters. |
| `TM_STORAGE_ALLOW_INSECURE_DEV` | Flag (`1` \| `true` \| `yes`) | `0` | No | When enabled, permits non-TLS connections, standalone MongoDB servers without transactions, and auto-seeding mock providers. Also supplies the default for every `*_SOURCE_OF_TRUTH` flag. |
| `TM_TRADING_STORE` | String (`memory` \| `mongodb`) | `memory` | No | Persistence engine for operation and service-snapshot stores. `mongodb` is required when `TM_ENVIRONMENT` is `production`; the API then fails closed instead of losing durable operations on restart. |

---

## 3. Worker Fleet Registration Flags

All worker services (except `sample-worker` which is always enabled) are registered dynamically based on these boolean flags:

| Variable Name | Type | Default Value | Forwarded To | Purpose & Description |
|---|---|---|---|---|
| `TM_TRADING_MARKET_WORKER_ENABLED` | Flag (`1` \| `0`) | `0` | Host Agent | Enables supervision and lifecycle management of `tm-trading-market-worker`. |
| `TM_TRADING_RESEARCH_WORKER_ENABLED` | Flag (`1` \| `0`) | `0` | Host Agent | Enables supervision and lifecycle management of `tm-trading-research-worker`. |
| `TM_TRADING_NEWS_WORKER_ENABLED` | Flag (`1` \| `0`) | `0` | Host Agent | Enables supervision and lifecycle management of `tm-trading-news-worker`. |
| `TM_TRADING_AI_WORKER_ENABLED` | Flag (`1` \| `0`) | `0` | Host Agent | Enables supervision and lifecycle management of `tm-trading-ai-worker`. |
| `TM_TRADING_NOTIFICATION_WORKER_ENABLED` | Flag (`1` \| `0`) | `0` | Host Agent | Enables supervision and lifecycle management of `tm-trading-notification-worker`. |

---

## 4. Market Worker Environment

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_TRADING_MARKET_SOURCE_OF_TRUTH` | Flag (`1` \| `true` \| `yes`) | `TM_STORAGE_ALLOW_INSECURE_DEV` | Authority flag. Defaults to the insecure-dev flag so a worker cannot dual-write with the legacy collector during cutover; a configuration failure exits with code `78`. |
| `TM_TRADING_MARKET_SYMBOLS` | Comma-separated | `BTCUSDT,ETHUSDT` (in dev) | Symbols monitored for market candle fetching. At most 50. |
| `TM_TRADING_MARKET_TIMEFRAME` | String | `1m` | Candle timeframe (e.g. `1m`, `5m`, `15m`, `1h`, `4h`, `1d`). |
| `TM_TRADING_MARKET_BARS` | Integer | `100` | Historical candle depth retrieved per cycle. Maximum 1000. |
| `TM_TRADING_MARKET_CYCLE_MS` | Milliseconds | `60000` | Polling interval between candle ingestion passes. Clamped to 5000..300000. |
| `TM_TRADING_MARKET_CYCLE_TIMEOUT_MS`| Milliseconds | `60000`| Maximum allowed duration for one market collection cycle. Clamped to 1000..300000. |
| `TM_TRADING_MARKET_HEARTBEAT_MS` | Milliseconds | `5000` | Heartbeat frequency sent to Host Agent. Clamped to 100..300000. |
| `TM_TRADING_MARKET_PROVIDER_ID` | String | None | Optional provider-instance id override. When unset the worker requires an unambiguous enabled provider set. |

---

## 5. Research Worker Environment

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_TRADING_RESEARCH_SOURCE_OF_TRUTH`| Flag (`1` \| `true` \| `yes`) | `TM_STORAGE_ALLOW_INSECURE_DEV` | Authority flag to write research event documents. Defaults to the insecure-dev flag so a worker cannot dual-write with the legacy collector. |
| `TM_TRADING_RESEARCH_SYMBOLS` | Comma-separated | `BTCUSDT,ETHUSDT` (in dev) | Target symbols analyzed during technical scanning cycles. At most 50. |
| `TM_TRADING_RESEARCH_METHODS` | Comma-separated | `vsa` | Analytical strategy engines activated for detection. |
| `TM_TRADING_RESEARCH_OWNER_SCOPE` | String | `default` (in dev) | Multi-tenant owner boundary for research events. Required outside development. |
| `TM_TRADING_RESEARCH_TIMEFRAME` | String | `1m` | Timeframe of input candles loaded for pattern recognition. |
| `TM_TRADING_RESEARCH_BARS` | Integer | `120` | Depth of closed candles inspected for pattern completion. Maximum 1000. |
| `TM_TRADING_RESEARCH_CYCLE_MS` | Milliseconds | `60000` | Frequency of scanning sweeps. Clamped to 5000..300000. |
| `TM_TRADING_RESEARCH_CYCLE_TIMEOUT_MS`| Milliseconds | `30000` | Hard deadline for research event scan cycle. |
| `TM_TRADING_RESEARCH_HEARTBEAT_MS` | Milliseconds | `5000` | Heartbeat frequency sent to Host Agent. |

---

## 6. News Worker Environment

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_TRADING_NEWS_SOURCE_OF_TRUTH` | Flag (`1` \| `true` \| `yes`) | `TM_STORAGE_ALLOW_INSECURE_DEV` | Authority flag to ingest and upsert news items. Defaults to the insecure-dev flag. |
| `TM_TRADING_NEWS_MAX_SOURCES_PER_CYCLE`| Integer | `25` | Maximum RSS/news feed endpoints polled in one cycle. Maximum 100. |
| `TM_TRADING_NEWS_MAX_ITEMS_PER_SOURCE` | Integer | `40` | Maximum fresh headlines parsed and recorded per source. Maximum 200. |
| `TM_TRADING_NEWS_CYCLE_MS` | Milliseconds | `60000` | News feed polling cycle interval. Clamped to 10000..3600000. |
| `TM_TRADING_NEWS_CYCLE_TIMEOUT_MS` | Milliseconds | `60000` | Maximum timeout before an HTTP feed fetch is cancelled. Clamped to 5000..600000. |
| `TM_TRADING_NEWS_HEARTBEAT_MS` | Milliseconds | `5000` | Heartbeat frequency sent to Host Agent. |

---

## 7. AI Worker & Provider Keys

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_TRADING_AI_CLAIM_MS` | Milliseconds | `5000` | Polling interval for claiming queued AI briefing jobs. |
| `TM_TRADING_AI_HEARTBEAT_MS` | Milliseconds | `5000` | Heartbeat frequency sent to Host Agent. |
| `TM_TRADING_AI_LEASE_MS` | Milliseconds | `300000` (5m) | Distributed fencing lease taken on claimed jobs. |
| `GEMINI_API_KEY` | String (Secret) | None | Google Gemini API key used by Gemini provider models. |
| `OPENAI_API_KEY` | String (Secret) | None | OpenAI API key used by OpenAI/ChatGPT models. |
| `OPENROUTER_API_KEY` | String (Secret) | None | OpenRouter API key used for unified multi-provider routing. |
| `ANTHROPIC_API_KEY` | String (Secret) | None | Anthropic API key used by Claude models. |
| `TM_TRADING_AI_*` | String (Secret) | None | Any credential prefixed with `TM_TRADING_AI_` is forwarded exclusively to `ai-worker`. `TM_TRADING_AI_OPENAI_API_KEY` is the default named credential (`AI_PROVIDER_API_KEY_ENV_PREFIX` / `DEFAULT_AI_PROVIDER_API_KEY_ENV` in `tm-trading-domain`). |
| `TM_TRADING_LIVE_PROVIDER_TESTS` | Flag | unset | No | Gate for the public live-provider contract tests; without it those tests are skipped rather than run. |

---

## 8. Notification Worker & Telegram Channel

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_TRADING_NOTIFICATION_CLAIM_MS` | Milliseconds | `5000` | Outbox polling delay between queue drain sweeps. |
| `TM_TRADING_NOTIFICATION_HEARTBEAT_MS`| Milliseconds | `5000` | Heartbeat frequency sent to Host Agent. |
| `TM_TRADING_NOTIFICATION_LEASE_MS` | Milliseconds | `60000` | Distributed fencing lease taken on outbox items. |
| `TM_TRADING_TELEGRAM_BOT_TOKEN` | String (Secret) | None | Telegram Bot token for sending messages. |
| `TM_TRADING_TELEGRAM_CHAT_ID` | String | None | Target chat / channel ID for notification dispatches. |
| `TM_TRADING_TELEGRAM_BASE_URL` | URL | `https://api.telegram.org` | Telegram API gateway base URL. Telegram secrets reach the API and the notification worker only; they never appear in Desktop state or logs. |

The notification cadence variables are validated by name: a non-numeric or zero value fails with the variable name in the message, never its value.

---

## 9. Host Agent and Desktop Client

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_AGENT_ID` | String | `local-agent` | Agent identity used by the Host Agent for its lock file and heartbeat. `apps/agent` also accepts `--agent-id`, which overrides the variable. |
| `TM_WORKER_DIR` | Path | Agent default directory | Directory the Host Agent looks in for worker executables. `--worker-dir` overrides it. |
| `TM_AGENT_STATE_DIR` | Path | Agent default directory | Directory holding the Host Agent checkpoint state. `--state-dir` overrides it. |
| `TM_SERVICE_ID` | String | Per service | Service identifier reported in worker hello frames. Set by the Host Agent. |
| `TM_SERVICE_INSTANCE_ID` | String | `<worker>@<agent-id>:<pid>` | Instance identifier for a running worker. |
| `TM_TRADING_DESKTOP_DATA_DIR` | Path | `<exe_dir>/data/desktop` | Directory for the Desktop `startup.log` report. Saved preferences (theme, style, accent, language, sidebar mode, window placement) live in `settings.json` under the OS app-config directory resolved through `directories`. |
| `TM_TRADING_MARKET_SYMBOLS` | Comma-separated | `BTCUSDT,ETHUSDT,SOLUSDT` | Fallback symbols the Desktop market panel uses while no watchlist is stored. At most 50. |
| `TM_TRADING_BINANCE_FUTURES_URL` | URL | Binance public futures base URL | Override for the futures ticker route used by the API market endpoints. |
| `TM_UPDATE_PUBLIC_KEY` | Hex string (64 chars) | Embedded default key | Optional build-time override (`option_env!`) for the Ed25519 public key used to verify updates in `apps/desktop/src/services/trusted_key.rs`. Private keys must never be committed or embedded. |

Every value above is read through `tm_trading_config::CombinedSource`, so a `.env` file at the repository root or next to the binary applies. A malformed `.env` does not stop the Desktop window: the run continues on the process environment plus safe defaults and reports the failure in the log, in `startup.log` inside the data directory, and in an in-app banner. `RUST_LOG` is the exception — `tracing_subscriber` reads it from the process environment, so launcher scripts export the file's values rather than relying on the reader.

---

## 10. Diagnostics and Test-only Variables

These are not part of the runtime configuration surface and must not be set in a release environment.

| Variable Name | Type | Default Value | Description |
|---|---|---|---|
| `TM_SAMPLE_WORKER_HEARTBEAT_MS` | Milliseconds | `5000` | Heartbeat cadence of the diagnostic `sample-worker`. |
| `TM_SAMPLE_WORKER_CYCLE_MS` | Milliseconds | Built-in default | Cycle cadence of the diagnostic `sample-worker`. |
| `TM_SAMPLE_WORKER_CRASH_AFTER_MS` | Milliseconds | `0` (disabled) | Injects a worker crash after the given delay so shutdown and restart behaviour can be observed. Set by `apps/agent --crash-after-ms`. |
| `TM_TRADING_TEST_MONGODB_URI` | MongoDB URI | None | URI used by the storage integration tests. Tests are skipped when it is unset; point it at an isolated throwaway database, never a shared one. |
| `TM_TRADING_LIVE_PROVIDER_TESTS` | Flag | unset | Gate that enables the public live-provider contract tests. |
