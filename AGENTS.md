# AGENTS.md — tm-trading-rust

Guidance for AI coding agents working in this repository.

## Authority

- Read `docs/TM-TRADING-RUST-MASTER-ROADMAP.md` completely before changing code.
- The roadmap is the authority for product scope, architecture, phases, dependencies, and acceptance criteria.
- The legacy repository `D:\Applications\tm-trading` is a migration reference only. Do not modify it from this project.
- Migration maps under `docs/migration/` are mandatory before domain code is ported.

## Product boundary

This project is information-first and read-only.

Never add:

- live/demo order placement, amendment, or cancellation;
- private exchange or broker trading credentials;
- order tickets, balances, positions, or portfolio execution controls;
- autonomous or AI-generated trading;
- an execution path from research signals to orders.

Legacy `exec/`, `simulation/`, exchange-demo, paper-order, bot-execution, and order-oriented APIs are excluded from the active product. Historical records may be read only when their meaning, provenance, and owner scope are explicit.

TM Hub remains the only authority for users, identities, sessions, roles, permissions, route catalogs, and shared application configuration.

## Language

All source code, comments, logs, identifiers, commit messages, and technical documentation must be in English. User-facing strings must use the UI localization layer.

## Architecture boundaries

- Use a Cargo workspace with a small number of well-defined processes.
- `domain` must not depend on UI, Axum, MongoDB, or provider SDKs.
- `contracts` must not contain database-specific BSON models.
- `api-client` may depend only on public versioned contracts.
- The API never spawns arbitrary processes and never contains continuous worker loops.
- Exactly one Host Agent owns worker processes on a host.
- Workers use a static registry; never accept shell strings or arbitrary executables from a client.
- Desktop and Web clients use the same `/api/v1` contracts and never connect directly to MongoDB.
- Provider and bot secrets stay in a secret store, never in ordinary documents, URLs, logs, diagnostics, or UI state.

## Reliability invariants

- Desired state, observed state, and readiness are separate. A running PID is not `READY`.
- Every state-changing operation has an operation ID, idempotency key, correlation ID, durable status, and bounded expiry.
- Queue claims are atomic and lease-protected; stale work expires instead of running later.
- Process liveness and functional readiness are checked separately.
- Windows graceful shutdown uses an explicit worker control channel, not an assumed `SIGTERM`.
- A skipped cycle is not a successful cycle.
- Unknown outcomes remain unknown; do not report an unobserved action as successful.
- UTC is used in storage and APIs. Keep observation, ingestion, publication, and update times distinct.
- Stored research output carries schema, producer, input, and quality provenance.

## Workflow

For every phase or vertical slice:

1. Inspect relevant code, contracts, tests, and data structures.
2. Map dependencies and compatibility requirements.
3. Implement the smallest complete slice.
4. Test new behavior first where practical.
5. Run formatting, Clippy, targeted tests, and workspace tests as feasible.
6. Compare old and new behavior with fixtures for ports.
7. Update architecture, API, migration, provider, and operations documentation.
8. Report changed files, exact command results, limitations, risks, and rollback.
9. Commit one coherent conventional commit per logical slice.

Never claim a command passed unless it was actually run and observed. Use only `PASS`, `FAIL`, `NOT RUN`, `BLOCKED`, and `SKIPPED` for result reporting.

## Git and safety

- Keep `main` buildable and work in small reviewable commits.
- Do not delete legacy data, indexes, files, or deployments as part of a replacement.
- Do not perform destructive production migrations or deploy unreviewed branches.
- If a required credential, live contract, provider permission, or production dataset is unavailable, implement the safe path and mark the external verification `BLOCKED` with the exact requirement.
- Do not weaken or suppress quality checks to obtain a green build.

## Workspace layout & commands

- The repository is a Cargo **virtual workspace** pinned to Rust `1.100.1` (`edition = "2024"`, `unsafe_code = "forbid"`). Bare `cargo run` cannot select among the 9 binaries and Cargo does not allow aliasing built-in `run`.
- Use `.cargo/config.toml` shortcuts for individual processes:
  - `cargo desktop` → `cargo run -p tm-trading-desktop`
  - `cargo api` → `cargo run -p tm-trading-management-api`
  - `cargo agent` → `cargo run -p tm-trading-agent`
- Use `.\scripts\dev.ps1` (or `./scripts/dev.sh`) to start the full development stack (API + Host Agent + enabled workers + Desktop).
- Desktop UI (`apps/desktop`) uses native **GPUI 0.3** via `gpui-kit` 1.1.0 (no Dioxus/WebView2):
  - `apps/desktop/src/app.rs`: `AppView` state, navigation, dialogs, `Render`
  - `apps/desktop/src/app/helpers.rs`: pure UI primitives, formatters, color/label helpers
  - `apps/desktop/src/app/worker.rs`: `WorkerCommand`, `WorkerUpdate`, background polling loop
  - `apps/desktop/src/app/screens/`: focused screen and slideover submodules (`overview`, `market`, `signals`, `news`, `briefings`, `providers`, `notifications`, `diagnostics`, `watchlists`, `settings`, `slideover`)
  - `apps/desktop/src/services/local_stack.rs`: loopback-only launcher for `scripts/start-all-services` (`-NoDesktop` / `--no-desktop`) and `scripts/stop-all-services`

## Desktop / GPUI conventions & gotchas

- **Settings persistence:** Keep `#[serde(default)]` on `Settings` so adding fields never breaks existing `settings.json` files. `auto_start_backend` (default `false`), `hide_console` (default `true`), and `powershell_mode` (`auto` | `pwsh` | `windows-powershell`, default `auto`) live in `settings.json`.
- **Windows shell & console handling (aligned with `tm-system-manager`):**
  - `PowerShellMode::Auto` prefers PowerShell 7 (`pwsh.exe`) for UTF-8 and falls back to Windows PowerShell 5.1 (`powershell.exe`).
  - Pass `CREATE_NO_WINDOW` (`0x0800_0000`) and `-WindowStyle Hidden` when `hide_console` is enabled; show `-WindowStyle Normal` when disabled.
  - Local start/stop script controls must only run when `TM_TRADING_API_URL` targets loopback (`127.0.0.1`, `localhost`, `::1`).
- **Accessibility & scrolling:**
  - Always give focused elements (including the root container) both `.id(...)` and `.role(...)` to expose an accessibility node.
  - Always assign `.id(...)` before `.overflow_y_scroll()`.
- **Overlays & state:**
  - Never mutate/clear menu or overlay open flags inside `render()`.
  - Every overlay must close cleanly on `Escape`, backdrop click, and its close/cancel button; keep overlay surfaces opaque.
  - Require a confirmation dialog for state-changing or destructive actions (service Start/Stop/Restart/Clear Retry Block, deletes, test notification, support bundle, stop local stack).
- **Tests:** Keep `#[cfg(test)]` modules at the end of files, and keep EN/VI parity in `apps/desktop/src/i18n.rs` (verified by `i18n::tests::every_key_has_both_languages`).

## Required verification

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo run -p tm-trading-contracts --example generate_openapi
git diff --exit-code -- docs/api/openapi.yaml
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/check-env-reference.ps1
```

When modifying `scripts/*.ps1`, also syntax-check them with `[System.Management.Automation.Language.Parser]::ParseFile(...)`.
