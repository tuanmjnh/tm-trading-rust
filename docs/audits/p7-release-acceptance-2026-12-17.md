# P7 Release Acceptance Report — 2026-12-17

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
| MongoDB integration tests | NOT RUN | `TM_TRADING_TEST_MONGODB_URI` is unset; a disposable database or replica set is required. |
| Full packaged runtime smoke (`start-all-services.cmd`, Desktop launch, workers, shutdown, checkpoint preservation) | NOT RUN | Requires a disposable MongoDB and starting services on the user's machine; not done in this session. |
| RustSec advisory re-scan | NOT RUN | `cargo-audit` not installed locally. |

The release gate is therefore **not** declared Local Windows MVP Ready: static checks, tests,
release build, OpenAPI drift, packaging and the extracted-package doctor check passed, but the
live runtime smoke test and RustSec re-scan remain open.
