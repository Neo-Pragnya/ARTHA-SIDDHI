# 08 — Frontend

A single-page JavaScript application served by the Rust binary. Dense, keyboard-friendly, built for scanning many symbols quickly and drilling into one.

## 1. Stack

| Need | Choice | Why |
|---|---|---|
| Language | JavaScript (ES modules) with JSDoc type annotations checked by the TypeScript compiler in `checkJs` mode | Plain JavaScript source as required, with type safety on API shapes and no compile step for types |
| Framework | React | Largest ecosystem for the table and chart integrations needed |
| Build | Vite | Fast dev server, static output that the Rust binary embeds |
| Price charts | TradingView Lightweight Charts | Free (Apache-2.0), small, fast on canvas, familiar look. Requires a visible TradingView attribution link. |
| Analytical charts | Apache ECharts | One library for the volatility surface heatmap, skew and term-structure lines, payoff diagrams, score history |
| Server state | TanStack Query | Caching, refetching and request de-duplication for REST |
| Live state | A small WebSocket client feeding an external store | Updates bypass React's render tree until the frame they are needed |
| UI state | Zustand | Layout, selections, filters |
| Tables | TanStack Table + row virtualisation | Scanner with hundreds of live-updating rows |
| Routing | React Router | |
| Styling | Tailwind CSS with a small set of design tokens | Dark theme first; light theme from the same tokens |
| Tests | Vitest, Testing Library, Playwright | Unit, component, end-to-end against mock mode |

API types are generated from the backend's OpenAPI document into a `.d.ts` file that the JSDoc annotations reference, so a backend contract change surfaces as a type error in the editor.

## 2. Structure

```
web/
  index.html
  src/
    main.jsx
    app/            router, layout shell, providers, theme
    api/            rest.js (fetch wrappers), ws.js (socket client), types.d.ts (generated), queries.js
    stores/         live.js (bars, scores, alerts by symbol), ui.js
    features/
      scanner/      Pump Radar table, filters, phase chips
      symbol/       symbol page: chart, score panel, timeline
      voldesk/      options screener, surface, structure explorer
      news/         global feed, item detail
      alerts/       inbox, rule editor
      lab/          replay controls, scenario picker, backtest results
      settings/     data mode, providers, usage and cost
    components/     Chart, ScoreBar, EvidenceList, PhaseBadge, Sparkline, DataBadge, ...
    lib/            format.js (numbers, dates in US Eastern), color.js, keys.js
```

## 3. Screens

### 3.1 Pump Radar (home)

```
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ VolRadar   [Radar] [Vol Desk] [News] [Alerts] [Lab]        ● MOCK  ⏱ 10:42:15 ET  feed: live  ⚙ │
├──────────────────────────────────────────────────────────────────────────────────────────────────┤
│ Phase: [All][Watch][Pump][Distribution][Dump]   Score ≥ [40]   Venue [Any]   ☐ Hide low confidence │
├──────┬───────┬────────┬───────┬───────┬──────┬───────┬────────┬──────────┬───────────┬───────────┤
│ Sym  │ Score │ Phase  │ Chg % │ RVOL  │ Z    │ Float │ Rot.   │ Catalyst │ Promo     │ Today     │
├──────┼───────┼────────┼───────┼───────┼──────┼───────┼────────┼──────────┼───────────┼───────────┤
│ ABCD │ ██ 77 │ PUMP   │ +62.1 │ 14.0× │ 5.2  │ 6.0M  │ 2.2×   │ none     │ high      │ ▁▂▅▇█▇    │
│ WXYZ │ █▌ 61 │ DISTR. │ +38.4 │  9.1× │ 4.1  │ 11M   │ 1.4×   │ thin     │ elevated  │ ▂▅█▇▅▄    │
│ ...                                                                                              │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

- Rows update in place; a cell flashes briefly on change. Sorting is stable while the pointer is over the table so rows do not jump away from a click.
- Selecting a row opens a side panel with the evidence breakdown; Enter opens the symbol page.
- Greyed rows are below the confidence threshold (doc 03 §6).

### 3.2 Symbol page

```
┌───────────────────────────────────────────────────────────┬─────────────────────────────────────┐
│ ABCD  $1.80  +62.1%   PUMP   Score 77   ↗ open in TradingView │ SCORE BREAKDOWN                  │
│ ┌───────────────────────────────────────────────────────┐ │ Susceptibility  0.92  ████████▌    │
│ │ candles + VWAP + Bollinger/Keltner                    │ │ Anomaly         0.77  ███████▌     │
│ │ markers: ▲ phase changes  ◆ news  ■ filings  ‖ halts │ │ Promotion       0.73  ███████      │
│ ├───────────────────────────────────────────────────────┤ │ Catalyst gap    1.00  ██████████   │
│ │ volume (coloured by RVOL)                             │ │ Confidence      0.84               │
│ ├───────────────────────────────────────────────────────┤ │ ─────────────────────────────────  │
│ │ pane: volatility ratio / squeeze / score history      │ │ EVIDENCE                           │
│ └───────────────────────────────────────────────────────┘ │ RVOL 14.0×            → 1.00       │
│ [1m][5m][1D]   overlays ▾   panes ▾                       │ Return z 5.2          → 0.80       │
├───────────────────────────────────────────────────────────┤ 5-day return +140%    → 0.65       │
│ TIMELINE                                                  │ VWAP distance 3.1 ATR → 0.70       │
│ 09:12  ◆ press release  "…strategic initiative…"  promo 0.8│ Float rotation 2.2×   → 0.68       │
│ 08:55  ‖ volatility halt (resumed 09:00)                  │ Float as of 2026-08   ⚠ stale      │
│ Fri    ■ 424B5 prospectus supplement   DILUTION (active)  │ ─────────────────────────────────  │
│                                                           │ [Explain]  [Add alert]  [Watch]    │
└───────────────────────────────────────────────────────────┴─────────────────────────────────────┘
```

- Tabs below the header: **Overview** (above), **Options** (disabled with "not optionable" when no chain exists), **Filings**, **Short data**.
- "Explain" requests the on-demand brief (doc 05 §4) and shows it with the list of items it was given.
- Every evidence row shows raw value, normalised value, and a warning icon when the input is stale or missing.

### 3.3 Vol Desk

- **Screener:** table of optionable symbols with IV30, IV Rank, IV Percentile, HV20, VRP, term slope, skew z-score, next earnings date, active signals. Filter presets: "rich premium", "cheap ahead of squeeze", "inverted term", "skew extreme".
- **Underlying view:** four linked panels —
  1. IV30 and HV20 over one year with rank and percentile.
  2. Term structure (IV by expiry) drawn over the realised-volatility cone.
  3. Skew curve (IV by delta) for a selected expiry, with the one-year band.
  4. Surface heatmap (strike × expiry).
- **Chain table** with platform-computed IV and Greeks, spread percentage, volume/open-interest flags.
- **Structure explorer:** choose a view (bullish, bearish, neutral, expecting a move); the regime map (doc 04 §7) lists consistent structures. Each shows a payoff diagram at expiry, breakevens against the expected-move band, maximum loss, and round-trip spread cost. Undefined-risk structures are marked.

### 3.4 News

Global feed with filters by category, source kind and credibility; a "promotional" toggle; grouping of syndicated duplicates. Selecting an item shows its classification, scores and linked symbols.

### 3.5 Alerts

Inbox of fired alerts with their evidence, and a rule editor: a form that builds the JSON rule expression (doc 07 §9) with a live preview of how many times the rule would have fired over the last 30 days of stored signals.

### 3.6 Lab

- **Replay:** pick a synthetic scenario or a recorded day; play, pause, step, set speed (1× to 600×). The whole UI runs on the virtual clock, shown in the header.
- **Truth overlay** (mock scenarios only): ground-truth phase boundaries drawn on the chart next to the detected ones, with lead time computed.
- **Backtest results:** precision at k, recall, lead-time histogram, precision–recall curve, per detector version.

### 3.7 Settings

Data mode and provider status; funnel caps; detector weights (read-only display of the active version); **usage and cost** — provider calls against plan limits and estimated month-to-date spend.

## 4. Real-time handling

The scanner can receive hundreds of updates a second during a busy open. Rendering each one would stall the page.

1. **One WebSocket**, multiplexed by channel (doc 11). The client resubscribes automatically after reconnect and requests a snapshot to close any gap.
2. Messages are written into a **plain mutable store outside React**, keyed by symbol.
3. A `requestAnimationFrame` loop marks changed keys and notifies subscribers **at most once per frame**. Components subscribe to the specific keys they render (`useSyncExternalStore`), so one symbol's update re-renders one row.
4. **Charts are updated imperatively** (`series.update(bar)`), never through React state.
5. When the tab is hidden, updates continue to accumulate in the store but rendering stops; on return, one render shows the current state.
6. The table is virtualised: only visible rows exist in the DOM.

## 5. Chart integration details

- Lightweight Charts provides candlesticks, volume histogram, line overlays, price lines and series markers. The backend supplies indicator series; the frontend does not recompute indicators. One implementation, one source of truth.
- Overlays (VWAP, bands) are line series on the main pane. Volatility ratio, squeeze and score history are separate panes synchronised on the time axis.
- Markers encode events: phase changes, news, filings, halts. Hovering a marker highlights the timeline row and vice versa.
- Expected-move bands on the daily chart are drawn as two price lines projecting to the selected expiry.
- Time axis is displayed in US Eastern regardless of the browser's zone; pre-market and after-hours sessions are shaded.

## 6. Design conventions

| Element | Convention |
|---|---|
| Score colour | A single sequential ramp from neutral to warning; not green/red, which is reserved for price direction |
| Phase badges | Fixed colour and icon per phase; never colour alone |
| Numbers | Tabular figures, right-aligned; percentages with one decimal; multiples with `×` |
| Staleness | A clock icon and muted colour on any value older than its expected refresh interval |
| Data delay | A persistent header badge: `MOCK`, `REPLAY`, `DELAYED 15m`, or `LIVE` |
| Disclaimers | Footer on every page: analysis only, not advice; "pump-pattern risk" wording throughout |
| Keyboard | `/` search symbol, `j`/`k` move rows, `Enter` open, `g r`/`g v`/`g n` switch sections, `space` play/pause in Lab |
| Accessibility | Contrast-checked tokens; all chart information also available in the adjacent table or evidence list |

## 7. Development workflow

- `vite dev` proxies `/api` and `/ws` to the Rust server running in mock mode. The frontend can be built entirely against mock data.
- End-to-end tests start the server with a fixed-seed scenario at high replay speed and assert on what the UI shows at known virtual times. Deterministic mock data makes these tests stable.
- Production: `vite build` output is embedded into the Rust binary and served with long-lived cache headers on hashed assets.
