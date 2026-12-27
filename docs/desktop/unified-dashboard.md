# TM Trading Rust — GPUI Desktop Control Center

> Status: Current as of the GPUI desktop migration (2026-12-22).<br>
> Framework: GPUI 0.3 via `gpui-kit` 1.1.0, native rendering, no WebView2.<br>
> Implementation: `apps/desktop/src` (`app.rs`, `app/helpers.rs`, `app/worker.rs`, `app/screens/`, `components/`, `layout/`, `services/`, `i18n.rs`).

## 1. Core Design Concept

The desktop is a native **GPUI** control center that reads only from the loopback Management API. It never connects to MongoDB, the Host Agent, or workers directly. The shell uses a **Bento** visual style with semantic theme tokens and has two levels of information:

- **Overview** (`Tổng quan`) is the daily dashboard. It shows the dashboard summary, market pulse, service fleet, and watchlists in one place.
- **Focused screens** in the sidebar show the full tables and forms for Market, Signals, News, Briefings, Providers, Notifications, Diagnostics, Watchlists, and Settings.

Details open in right-side **Slideovers**. State-changing or destructive actions always open a **confirmation dialog** first.

## 2. Shell Layout

1. **Title bar** (`components/titlebar.rs`) —
   - left: brand badge `TM`, app title, and version;
   - center-left: sidebar toggle and current page title;
   - right: refresh, notifications, settings buttons (icon-only with tooltips), then native window controls (minimize, maximize/restore, close).
   - the close button uses a red background and white icon on hover.
2. **Sidebar** (`layout/sidebar.rs`) — grouped navigation with three modes: Expanded, Rail, and Hidden. In Rail mode each group opens a popover with its items. Footer links open the Terms of Service and Security Policy slideovers.
   - **Workspace**: Overview.
   - **Intelligence**: Market, Signals, News, AI Briefings, AI Providers.
   - **System**: Notifications, Diagnostics, Watchlists, Settings.
3. **Status bar** (`layout/status_bar.rs`) — last refresh time, connection state, service readiness ratio, and the API URL.

Keyboard shortcuts: `F5` refresh, `Esc` close the top overlay, `Ctrl+1`…`Ctrl+9` jump to screens in sidebar order, `Ctrl+0` opens Settings. Every screen item also shows its shortcut in the sidebar.

## 3. Screens

| Screen | Shortcut | Content |
|---|---|---|
| Overview | `Ctrl+1` | Dashboard summary, Market Pulse movers, Service Fleet with Start/Stop/Restart and Clear Retry Block, Watchlist summary. |
| Market | `Ctrl+2` | Market overview (with reusable timeframe bar including `1M`), pulse, funding, liquidations, and market intelligence cards. Clicking a symbol opens it on the Chart screen. |
| Chart | `Ctrl+3` | Pure-GPUI `TradingChart` canvas (`components/trading_chart.rs`) with aligned volume (`Vol: In / Out / Off`), Candle/Line modes, `nice_price_step` gridlines, dashed current-price line, live crosshair, `Ctrl+Scroll` zoom, click-drag / `Shift+Scroll` history panning (`Latest →` jump), up to `1000` cached bars, and customizable pinned quick-bar (`1m`…`1M`, `6M`, `1Y`) via the `▾` dropdown. |
| Signals | `Ctrl+4` | Research event table (defaults to `15m`, persistent timeframe/limit/freshness filters) with quality, freshness, and direction; row opens the research-event Slideover; action to request an AI briefing job for an event. |
| News | `Ctrl+5` | News item table with publisher, timestamps, market group, tags, freshness; News detail Slideover; news sources and clusters tables. |
| Briefings | `Ctrl+6` | AI briefings list, AI job status, and briefing detail Slideover. |
| Providers | `Ctrl+7` | AI provider profiles, models, and task routes with create forms, test actions, and delete confirmation dialogs. |
| Notifications | `Ctrl+8` | Outbox queue, delivery summary, audit logs, and Send Test Notification confirmation dialog. |
| Diagnostics | `Ctrl+9` | Redacted system diagnostics, local tools (open logs/data folders, live log tail), and Generate Support Bundle confirmation dialog. |
| Watchlists | — | Create, replace symbols, and delete owner-scoped watchlists; delete uses a confirmation dialog. |
| Settings | `Ctrl+0` | Theme mode (System/Light/Dark), visual style preset, accent color preset, language (EN/VI), sidebar mode, read-only connection/settings path info, and Local stack controls (auto-start backend, hide console window, PowerShell selection, Start/Stop local stack on loopback URLs, open API & Services Manager slideover). |

## 4. Overlays and Confirmations

| Interaction | Trigger | Overlay Type |
|---|---|---|
| Research event detail and provenance | Signals row / overview | Slideover |
| News story detail | News row | Slideover |
| AI briefing detail | Briefings row | Slideover |
| API & Services Manager | Settings → Local stack | Slideover (compact Start/Restart/Stop All icon bar, core daemon PID/RAM/CPU + Copy PID + live log tail, full worker catalog with individual Start/Stop/Restart context menus) |
| Terms of Service / Security Policy | Sidebar footer buttons | Slideover |
| Start / Stop / Restart / Clear Retry Block | Service Fleet / Manager actions | Confirmation dialog |
| Delete watchlist, provider, model, route | Row delete action | Confirmation dialog |
| Send test notification | Notifications action | Confirmation dialog |
| Generate support bundle | Diagnostics action | Confirmation dialog |
| Stop local API & services | Settings / Manager → Stop All | Confirmation dialog |

Overlay header, panel, and card surfaces use fully opaque theme colors so content behind the overlay never shows through, even when the glass opacity setting is below 100%. Escape, the close button, Cancel, or a backdrop click closes the top overlay.

## 5. Theme, Appearance, and Localization

- **Theme mode**: System (follows OS appearance), Light, Dark.
- **Visual styles**: Minimal, Glass, Metro, Elevated, Soft, Contrast. Each style applies its own radius and opacity defaults.
- **Accent color**: 20 presets (Tailwind-style palette), applied consistently through `Theme`.
- **Sidebar**: Expanded, Rail, Hidden, saved immediately.
- **Language**: English and Vietnamese. All user-facing labels and enum values (service readiness, signal quality/freshness, news level/direction/health, notification channel/priority/state, job/operation status, diagnostics yes/no) come from `i18n.rs`. Raw API error text, identifiers, and URLs remain in their source form.
- Preferences save to `settings.json` in the OS app-config directory. `TM_TRADING_LOCALE` overrides the saved language at startup.

## 6. Data Truth Rules

- A numeric value is shown only when its query succeeded. A failed section shows an error banner and an empty state, never a zero or placeholder.
- When the API is unreachable, lists clear to an empty state instead of staying on a loading message. Previous data is replaced by the error state and repopulates after the API returns.
- `last_candle_at` is the stored candle open time; it is labeled as the last closed candle, not a live price.
- `last_sent_at` is the outcome time of the newest confirmed delivery.
- No execution, order, balance, or position controls exist in the UI.

## 7. Chart Engine and Timeframes

- **Canvas renderer** (`components/trading_chart.rs`): draws candles, wicks, aligned volume bars, nice rounded price grid ticks (`1 / 2 / 5 × 10ⁿ`), dashed current-price line, adaptive time axis labels, and live crosshair pills directly on a GPUI canvas in `O(visible_bars)` float math.
- **Timeframes and range presets** (`components/timeframe_bar.rs`): supports canonical intervals `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w`, and uppercase `1M` (monthly — distinct from `1m` minute), plus range presets `6M` (`1d`, 180 bars) and `1Y` (`1d`, 365 bars). All items can be pinned or unpinned from the `▾` dropdown and persist in `settings.json` (`favorite_timeframes`).
- **Constant candle width across timeframes**: `bar_step` and `body_w` are derived from the active zoom level (`target_visible_bars`), right-aligning sparse higher-timeframe histories instead of stretching candles.
- **History buffer**: Management API `MAX_BARS` and Desktop `CHART_CACHE_LIMIT` both allow up to `1000` bars per request (matching Binance Spot `/api/v3/klines`). On timeframes `> 1m` where local MongoDB history is shorter than requested, the API supplements read-only closed public klines from Binance.
- **Stale API safeguard**: if the UI requests `1M` and an older running API returns `1m`, the chart shows an amber warning banner prompting a rebuild/restart of `tm-trading-management-api`.

## 8. Startup and Local State

- `startup.log` is written to `<exe_dir>/data/desktop`, overridable with `TM_TRADING_DESKTOP_DATA_DIR`.
- Settings and window placement live in the OS app-config directory (`settings.json` and window state) through `directories`.
- Desktop exit never stops the Agent or workers.
