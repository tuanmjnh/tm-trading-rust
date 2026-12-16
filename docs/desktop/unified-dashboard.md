# TM Trading Rust — Unified Desktop Dashboard Architecture

## 1. Core Design Concept

The TM Trading Desktop UI uses one **single-dashboard** layout. There is no top-level
tab navigation. Primary metrics, service state, watchlist, research events, news, and AI
briefings are visible on one screen. Detail views and configuration open as `Modal` or
`Slideover` overlays.

- The desktop polls `/api/v1/dashboard/summary` for the KPI strip. Each KPI shows a real
  repository aggregate or `—` when the section reports `ERROR`. The API also sets a
  section `status` (`ok`, `empty`, `partial`, `stale`, `error`) and an `error_code`.
- Worker KPI counts exclude the diagnostic `sample-worker`.
- Localization uses the EN/VI `i18n` layer for user-facing labels.

## 2. Dashboard Layout (Current)

1. **Title bar** — brand, connection state, business-worker readiness ratio, last refresh
   time, language switch, quick settings dropdown, window controls.
2. **KPI strip** — six cards sourced from `GET /api/v1/dashboard/summary`:
   Market (tracked symbols, closed candles, last candle time), Signals (all-time and 24h
   counts), News (all-time, 24h and enabled sources), AI (briefings, queued and completed
   jobs), Notifications (sent, queued, failed), Workers (ready/total plus running,
   degraded, failed and stopped counts).
3. **Market Pulse** — ranked movers from `/api/v1/market/pulse` (bounded rows).
4. **Service Fleet** — per-worker chips with readiness, retry-blocked marker, and a
   `Clear Retry Block` action; opens the service detail slideover.
5. **Funding & Liquidation** and **Market Intelligence** summaries.
6. **Watchlist** — visible table for the authenticated owner's watchlists with latest
   closed candle price, change, volume, last closed time, source state, and latest signal.
   Rows are bounded to 100.
7. **Signal Center** — visible research event table (newest first, API-bounded to 25 rows)
   with quality, freshness, source, and detail slideover.
8. **News & Events** — visible news table (API-bounded to 25 rows) with publisher,
   published and ingested timestamps, market group, tags, and freshness.
9. **AI Briefings** — visible briefing list with job status and evidence counts, plus a
   request form for the selected research event.

## 3. Detail Views via Overlays

| Interaction | Trigger | Overlay Type |
|---|---|---|
| Service details and logs | Service row or fleet | `Slideover` |
| Research event provenance | Signal row or KPI | `Slideover` |
| News detail | News row or KPI | `Slideover` |
| AI briefing detail | Briefing row or KPI | `Slideover` |
| Watchlist management | Watchlist header or KPI | `Modal` |
| AI providers, models, routes | Settings dropdown | `Slideover` |
| Notifications and outbox | Settings dropdown or KPI | `Slideover` |
| Diagnostics and backup | Settings dropdown | `Slideover` |
| Funding and liquidation | Panel button | `Slideover` |
| Market intelligence | Panel button | `Slideover` |

## 4. Data Truth Rules

- A numeric value is shown only when its query succeeded. A failed section shows `—` and
  the error banner, never a zero or placeholder.
- The desktop keeps the last good summary in memory and shows the API error banner when a
  refresh fails.
- `last_candle_at` is the stored candle open time; it is labeled as the last closed
  candle, not a live price.
- `last_sent_at` is the outcome time of the newest confirmed delivery.
- No execution, order, balance, or position controls exist in the UI.
