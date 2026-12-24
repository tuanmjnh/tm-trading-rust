# TM Trading Rust — Configuration Overview

## 1. Architectural Philosophy

TM Trading Rust is an information-first, read-only trading intelligence and operational platform built in Rust. It does not execute live orders, hold broker trading credentials, or alter user accounts. Central identity, RBAC, and credentials reside in TM Hub.

The application runtime is composed of three tiers:
1. **Desktop Client (`apps/desktop`)**: Native GPUI 0.3 desktop UI (through `gpui-kit` 1.1.0, no web view or WebView2 runtime) interacting with the loopback Management API.
2. **Management API (`apps/management-api`)**: Axum-based HTTP server managing service states, settings, telemetry, market snapshots, AI jobs, and notification outbox queues.
3. **Host Agent (`apps/agent`) & Supervised Workers (`workers/*`)**:
   - The single Host Agent oversees 6 dedicated worker processes.
   - Child processes are isolated (`env_clear()`) and selectively receive allowlisted variables based on their service definition.
   - Inter-process communication occurs over standard stdin/stdout using line-delimited JSON (`worker.v2` schema).

---

## 2. Configuration Sources & Precedence

Configuration is resolved in the following priority order:
1. **Process Environment Variables**: Exported in the running shell or injected by launcher scripts.
2. **Local `.env` File**: Placed at the repository root or application binary folder.
3. **Built-in Safe Defaults**: Documented default values compiled into the application binaries.

### 2.1 One loader, one parse policy

`scripts/lib/load-env.sh` (POSIX), `scripts/lib/load-env.ps1` (Windows), and `tm_trading_config::DotenvSource::parse_reader` (Rust) implement the same policy. A process never parses `.env` on its own, and no reader uses raw `std::env::var` for configured values; it reads through `CombinedSource`.

| Rule | Behaviour |
|---|---|
| Encoding | UTF-8; a byte-order mark is stripped on line 1 only |
| Line endings | CRLF and LF are both accepted |
| Ignored lines | Blank lines, and lines whose first non-whitespace character is `#` |
| `export` prefix | Case-insensitive `export ` prefix is removed, then the line is trimmed |
| Delimiter | Only the first `=` separates the name from the value |
| Trimming | The name and the value are trimmed |
| Quotes | One matching surrounding pair is removed; interior `#`, `=`, quotes and spaces stay literal |
| Names | Must match `^[A-Za-z_][A-Za-z0-9_]*$` |
| Repeated names | The last definition wins; the replacement is recorded as a `DotenvDiagnostic` carrying the name and both line numbers, never a value |
| Invalid lines | An empty name, a missing delimiter, or an invalid name fails with the 1-based line number |
| Validation order | The whole file is validated before any value is applied |
| Secrets | Names ending in `TOKEN`, `SECRET`, `PASSWORD`, `PASSPHRASE`, `CREDENTIAL`, `AUTH`, `APIKEY`, `API_KEY`, `KEY`, `DSN`, or `URI` are secret-shaped; credential values are reported as `[set]`, never printed |

### 2.2 A malformed file is an error, not a silent default

`CombinedSource::load()` is the fallible entry point: an unreadable or malformed `.env` returns `ConfigError`. A configuration failure exits with code **78** (`EX_CONFIG`) — `tm_trading_config::CONFIGURATION_EXIT_CODE`, `tm_trading_agent_protocol::WORKER_CONFIGURATION_EXIT_CODE`, `TM_ENV_EXIT_CONFIGURATION` — so a launcher and the Host Agent both distinguish "bad configuration" from "runtime failure". A GUI cannot exit 78 usefully, so Desktop keeps running on the process environment plus safe defaults and reports the failure in the log, in `startup.log` next to the data directory, and in a user-interface banner. The error text names variables and line numbers only; it never contains a value.

---

## 3. Configuration Segments

| Configuration Area | Key Purpose | Primary Environment Variables |
|---|---|---|
| **API & Security** | Loopback binding and bearer tokens | `TM_TRADING_API_URL`, `TM_TRADING_LOCAL_API_TOKEN`, `TM_TRADING_AGENT_TOKEN` |
| **Persistence** | MongoDB connection & dev mode | `TM_DATABASE_URI`, `TM_DATABASE_NAME`, `TM_STORAGE_ALLOW_INSECURE_DEV` |
| **Worker Enablement** | Opt-in worker service registration | `TM_TRADING_MARKET_WORKER_ENABLED`, `TM_TRADING_RESEARCH_WORKER_ENABLED`, etc. |
| **Market Data** | Binance/Mock candle ingestion | `TM_TRADING_MARKET_SOURCE_OF_TRUTH`, `TM_TRADING_MARKET_SYMBOLS`, `TM_TRADING_MARKET_TIMEFRAME` |
| **Research Analysis** | Multi-method signal scans (VSA, etc.) | `TM_TRADING_RESEARCH_SOURCE_OF_TRUTH`, `TM_TRADING_RESEARCH_METHODS`, `TM_TRADING_RESEARCH_SYMBOLS` |
| **News Ingestion** | RSS and news stream ingestion | `TM_TRADING_NEWS_SOURCE_OF_TRUTH`, `TM_TRADING_NEWS_MAX_SOURCES_PER_CYCLE` |
| **AI Briefings** | LLM provider integration & job execution | `TM_TRADING_AI_CLAIM_MS`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY`, `OPENAI_API_KEY` |
| **Notifications** | Outbox draining & Telegram delivery | `TM_TRADING_TELEGRAM_BOT_TOKEN`, `TM_TRADING_TELEGRAM_CHAT_ID` |

---

## 4. Environment Forwarding Discipline

To prevent credential leakage and accidental privilege escalation:
- The Host Agent **clears the child process environment** before spawning any worker.
- Variables are forwarded according to dedicated allowlists:
  - `MARKET_WORKER_ENVIRONMENT`: Database URI, allow-insecure-dev, market symbols, intervals, source-of-truth.
  - `RESEARCH_WORKER_ENVIRONMENT`: Database URI, allow-insecure-dev, research symbols, methods, intervals, source-of-truth.
  - `NEWS_WORKER_ENVIRONMENT`: Database URI, allow-insecure-dev, limits, source-of-truth.
  - `AI_WORKER_ENVIRONMENT`: Database URI, allow-insecure-dev, lease intervals, plus credentials matching `TM_TRADING_AI_*`, `GEMINI_API_KEY`, `OPENAI_API_KEY`, `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY`.
  - `NOTIFICATION_WORKER_ENVIRONMENT`: Database URI, allow-insecure-dev, claim intervals, `TM_TRADING_TELEGRAM_*`.
