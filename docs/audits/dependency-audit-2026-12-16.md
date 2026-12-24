# Dependency Audit — 2026-12-16

> **Historical note (2026-12-22):** This audit records the lockfile before the desktop migrated from Dioxus/WebView2 to native GPUI 0.3 via `gpui-kit` 1.1.0. The Dioxus/wry/WebView2 dependency paths listed below are no longer part of the workspace.

Scope: workspace lockfile at `Cargo.lock` after upgrading `cookie` for
`RUSTSEC-2026-0594`. The previous CI audit (`2026-12-07`) reported one advisory,
five unmaintained-dependency warnings and two unsoundness warnings.

## Remediated advisory

| Advisory | Crate | Path | Before | After | Status |
|---|---|---|---|---|---|
| `RUSTSEC-2026-0594` (`CVE-2026-140014`, private cookie nonce reuse after fork) | `cookie` | `wry 0.53.5 -> dioxus-desktop 0.7.10 -> dioxus 0.7.10 -> tm-trading-desktop` | `0.18.2` | `0.18.4` | Fixed. `wry` requires `cookie 0.18`, so the lockfile was updated with `cargo update -p cookie --precise 0.18.4`; no manifest or source change was needed. |

`worker/health` checks run after the lockfile change: `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
and `cargo build --workspace --release` (see the final report for the exact run).

## Reviewed transitive warnings

Paths were verified with `cargo tree --target all -i <crate>` on this lockfile.
None of the packages below is a direct dependency of a workspace crate except
`chrono-tz` (via `tm-trading-research-engine`).

| Crate | Version | Dependency path | Platform / use | Disposition |
|---|---|---|---|---|
| `chrono` | `0.4.45` | Workspace crates (`agent`, `agent-protocol`, `research-engine`, workers, API, desktop) and `chrono-tz` | All platforms; timestamps and UTC handling | Current maintained release. No upgrade needed. |
| `chrono-tz` | `0.10.4` | `tm-trading-research-engine` (direct) -> `management-api`, `research-worker` | All platforms; exchange/calendar time zones | Current release. No upgrade available without a manifest change. |
| `fxhash` | `0.2.1` | `selectors 0.24.0 -> kuchikiki -> wry -> dioxus-desktop -> tm-trading-desktop` | Desktop only; HTML selector hashing inside the embedded WebView crate | Transitive, desktop-only, not exposed to untrusted HTML input by our code. Track upstream `wry`/Dioxus updates; not a release blocker for the local Windows MVP. |
| `paste` | `1.0.15` | `rav1e 0.8.1 -> ravif -> image -> dioxus-desktop -> tm-trading-desktop` | Desktop build only; image codec macro inside `image` | Transitive proc-macro, desktop-only. Replaced when Dioxus updates its `image` dependency. Not a release blocker. |
| `proc-macro-error` | `1.0.4` | `glib-macros 0.18.5` / `gtk3-macros 0.18.2` -> `glib`/`gtk` -> `wry`/`tao`/`tray-icon` -> `dioxus-desktop` | Linux GTK targets only; not compiled on Windows (`cargo tree` without `--target all` reports nothing) | Transitive, Linux desktop only, build-time macros. Not a Windows release blocker. |
| `glib` | `0.18.5` | `atk`, `cairo-rs`, `gdk`, `gtk`, `webkit2gtk`, `soup3`, `javascriptcore-rs`, `libappindicator` -> `tray-icon`/`wry`/`tao` -> `dioxus-desktop` | Linux GTK targets only; not compiled on Windows | Transitive, Linux desktop only. Fixed by Dioxus/wry moving to GTK 4; not a Windows release blocker. |
| `rand` | `0.7.3` | `phf_generator 0.8.0` (build dependency) -> `phf_codegen 0.8.0` -> `selectors` -> `kuchikiki` -> `wry` -> `dioxus-desktop` -> `tm-trading-desktop` | Desktop build script only | Transitive build dependency; no runtime use. Not a release blocker. |

## Notes

- No `ignore`, allow-list or policy override was added to suppress any advisory.
- This audit was performed by source/lockfile inspection and `cargo tree`. A
  fresh `cargo audit` run was **NOT RUN** in this session because `cargo-audit`
  is not installed in the local toolchain; the CI dependency-audit job must be
  re-run to confirm the RustSec database result for the updated lockfile.
