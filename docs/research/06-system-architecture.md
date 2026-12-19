# 06 — System architecture

## 1. Shape

One Rust process, one static JavaScript bundle, two embedded data stores. No broker, no cache server, no container orchestration.

```
                         ┌──────────────────────────── volradar (one Rust binary) ─────────────────────────────┐
                         │                                                                                      │
  DATA PROVIDERS         │   INGEST            COMPUTE                      DECIDE              SERVE           │
 ┌──────────────┐        │  ┌─────────┐      ┌──────────────┐           ┌────────────┐      ┌───────────────┐  │      ┌──────────────┐
 │ mock         │        │  │ market  │ bars │ indicator    │ features  │ pump       │      │ REST  (axum)  │◀─┼─────▶│  Browser UI  │
 │ replay       │───────▶│  │ ingest  │─────▶│ engine       │──────────▶│ detector   │─┐    │ WebSocket     │──┼─────▶│  React +     │
 │ live: stocks │        │  │         │      │ (per-symbol  │           │ + phase    │ │    │ static files  │  │      │  Lightweight │
 │ live: options│        │  ├─────────┤      │  state)      │           │ tracker    │ │    └───────▲───────┘  │      │  Charts      │
 │ live: news   │        │  │ options │chain ├──────────────┤           ├────────────┤ │sig         │          │      └──────────────┘
 │ EDGAR, halts │        │  │ ingest  │─────▶│ options      │ metrics   │ options    │ ├──▶ event bus (signals, │
 │ short data   │        │  ├─────────┤      │ engine       │──────────▶│ signals    │ │    alerts, updates)    │      ┌──────────────┐
 └──────────────┘        │  │ news    │items ├──────────────┤           ├────────────┤ │         │              │      │ Notifiers    │
                         │  │ ingest  │─────▶│ catalyst     │ assess.   │ alert      │◀┘         └──────────────┼─────▶│ webhook,     │
  ┌──────────────┐       │  └─────────┘      │ engine       │──────────▶│ rules      │                          │      │ email, chat  │
  │ TradingView  │──webhook──────────────────────────────────────────▶  └────────────┘                          │      └──────────────┘
  │ alerts       │       │                                                                                      │
  └──────────────┘       │   scheduler (daily scan, backfills, housekeeping)        clock (real or virtual)     │
                         │                                                                                      │
                         │   STORAGE:   SQLite (state, signals, news, IV history)   Parquet files (bars, chains)│
                         └──────────────────────────────────────────────────────────────────────────────────────┘
```

## 2. Components

| Component | Responsibility | Depends on |
|---|---|---|
| **Providers** | Fetch data from outside (or generate it) behind four traits: market data, options, news, reference | Network or generator |
| **Ingest** | Normalise provider payloads to domain events, apply split adjustments, publish to the bus, persist | Providers, storage |
| **Indicator engine** | Hold per-symbol streaming state; turn bars into feature vectors | Nothing external — pure |
| **Options engine** | Solve implied volatility, build surface metrics, keep IV history | Pure, plus risk-free rate input |
| **Catalyst engine** | Dedupe, link, classify and score text items | Optional language-model labeler |
| **Detectors** | Pump score, phase tracker, dump warning, options signals | Feature vectors and assessments only |
| **Alert rules** | Evaluate user rules against signals; deduplicate; route notifications | Signals |
| **API** | REST for queries, WebSocket for pushes, static file serving for the UI | Storage, bus |
| **Scheduler** | Daily scan, backfills, IV history snapshot, retention | Clock |
| **Clock** | Real time in live mode, virtual time in mock and replay | — |

The engines and detectors perform no I/O. They take events and return events. That is what makes them identical in live, replay and backtest, and unit-testable without mocks.

## 3. Event flow

All inter-component communication is typed events over in-process channels.

| Event | Producer | Consumers |
|---|---|---|
| `BarClosed { symbol, timeframe, bar }` | Market ingest | Indicator engine, storage, WebSocket |
| `ChainSnapshot { symbol, ts, contracts }` | Options ingest | Options engine, storage |
| `NewsItemArrived { item }` | News ingest | Catalyst engine, storage, WebSocket |
| `HaltEvent`, `FilingEvent` | News ingest | Catalyst engine, detectors |
| `FeaturesUpdated { symbol, features }` | Indicator engine | Detectors |
| `VolMetricsUpdated { symbol, metrics }` | Options engine | Detectors, WebSocket |
| `AssessmentUpdated { symbol, catalyst, promotion }` | Catalyst engine | Detectors |
| `SignalEmitted { signal }` | Detectors | Alert rules, storage, WebSocket |
| `AlertFired { alert }` | Alert rules | Notifiers, storage, WebSocket |
| `CandidatePromoted / Demoted { symbol }` | Daily scan, detectors | Ingest (subscribe / unsubscribe), news ingest (targeted backfill) |

Channel types: a broadcast channel for fan-out events the UI also wants; bounded queues for work that must not be dropped (persistence); a "latest value wins" channel for snapshots. Slow WebSocket clients are dropped from broadcast rather than allowed to apply back-pressure to ingest.

## 4. The funnel

The mechanism that makes whole-market coverage cheap. Each stage narrows the set and unlocks more expensive data.

```
 Stage 0  UNIVERSE          ~10,000 listed symbols      1 grouped daily-bars request per day
            │  filter: price, dollar volume, susceptibility ≥ 0.3 or daily anomaly present
            ▼
 Stage 1  CANDIDATES        100–300 symbols             minute bars (polling or stream), halts feed
            │  filter: PumpScore ≥ 40, or any options signal, or user watchlist
            ▼
 Stage 2  ACTIVE            20–50 symbols               news + filings backfill, mention counts,
            │                                           option chain snapshots (if optionable)
            │  filter: PumpScore ≥ 60, phase change, user request
            ▼
 Stage 3  FLAGGED           0–10 per day                language-model labels; brief on demand
```

- The user's watchlist is always at stage 2 regardless of score.
- Stage sizes are configuration caps. When a cap is reached, the lowest-scored member is demoted, so provider usage is bounded and predictable.
- Each stage records why a symbol entered it; the UI shows that trail.

## 5. Run modes

Selected by configuration; the code above the provider traits is identical in all three.

| Mode | Providers | Clock | Use |
|---|---|---|---|
| `mock` | Synthetic scenario generator | Virtual, any speed | Development, demos, tests, detector tuning with known truth |
| `replay` | Recorded provider payloads read from disk | Virtual, any speed | Reproducing a real day, regression tests, backtests |
| `live` | Vendor adapters | Real | Operation |

Live mode can run with `record = true`, writing raw provider payloads to disk. Every live day therefore becomes a replayable test case at no extra cost.

A fourth, hybrid configuration is useful early: live free sources (filings, halts, delayed bars) with mock options.

## 6. Latency and capacity

| Path | Budget | Notes |
|---|---|---|
| Bar arrival → features → score → WebSocket frame | under 50 ms in process | Indicator updates are O(1) per bar per indicator |
| Browser render of an update | under 200 ms | Batched to one paint per animation frame |
| Daily whole-market scan | under 10 s | 10,000 symbols × 250 daily bars, single core, from Parquet |
| Option surface for one underlying | under 5 ms | About 1,000 root-finds |
| Memory | under 500 MB | 300 candidates × (390 one-minute bars × several days + indicator state); 10,000 symbols × compact daily state |

The system's latency floor is the data plan, not the code: with 15-minute-delayed data, everything is 15 minutes late however fast the pipeline is.

## 7. Storage layout

```
data/
  volradar.sqlite                 state: symbols, signals, alerts, rules, news, filings, halts, iv_history, watchlists
  bars/
    1d/date=2026-11-24/part.parquet         one file per day, all symbols
    1m/symbol=ABCD/date=2026-11-24.parquet  candidates only
  options/
    snapshots/date=2026-11-24/symbol=XYZ.parquet
  raw/                            recorded provider payloads (replay input), 30-day retention
  mock/                           scenario definitions and generated fixtures
```

- **SQLite** in write-ahead-log mode: one writer task, many readers. Holds everything that is looked up by key or needs transactions.
- **Parquet**: append-only, compressed, columnar. A year of daily bars for the whole market is tens of megabytes.
- **DuckDB** (embedded) reads the Parquet directly for backtests and ad-hoc research queries. It is not on the live path.
- Backup = copy the `data/` directory.

**Upgrade path** if this outgrows one machine or one user: PostgreSQL with a time-series extension replaces SQLite and Parquet; the storage trait is the only code that changes.

## 8. Deployment

| Option | Cost | Notes |
|---|---|---|
| Local machine | $0 | The default. Run the binary; open the browser. |
| Small virtual server (2 vCPU, 4 GB) | about $5–8/month | For alerts while your machine is off. The binary serves the UI itself, so there is no separate web host. |

- The frontend build output is embedded in the binary at compile time: one file to deploy.
- TLS and access control on a server: put the binary behind a reverse proxy with automatic certificates, or reach it over a private network overlay and expose nothing publicly. The second is simpler and safer for a single user.
- Process supervision: a system service unit with restart-on-failure.

## 9. Security

| Concern | Measure |
|---|---|
| Vendor API keys | Environment variables or a local secrets file outside version control; never sent to the browser; never logged |
| UI access on a server | Single-user: bind to localhost or a private network. Multi-user later: session auth. |
| TradingView webhook endpoint | Shared secret in the payload, checked in constant time; allow-list of source addresses; payloads treated as untrusted data |
| News and filing text | Untrusted. Rendered as text, never as HTML. Passed to the language model as delimited data with no tools available. |
| Outbound requests | Fixed allow-list of provider hosts; per-provider rate limiters; no user-supplied URLs fetched |
| Personal details | The only identifying value sent outward is the caller identification EDGAR requires, set explicitly in configuration |

## 10. Observability

- Structured logs with a span per pipeline stage.
- A `/metrics` endpoint: events per second per channel, channel lag, provider calls and errors per provider, per-stage symbol counts, signal counts by kind.
- **Provider usage ledger** in SQLite: calls per provider per day against the plan's limits, and an estimated month-to-date cost including language-model tokens. Shown on the settings page. This is the control that keeps "least cost" true in practice.
- **Data freshness indicator** in the UI header: last bar time per feed, and a visible "delayed 15 min" badge when applicable.

## 11. Failure behaviour

| Failure | Behaviour |
|---|---|
| Provider outage or rate limit | Exponential backoff with jitter; feed marked stale in the UI; detectors stop emitting for affected symbols rather than scoring stale data |
| WebSocket feed disconnect | Reconnect, then backfill the gap by REST before resuming, so indicator state has no holes |
| Process restart | Rebuild in-memory indicator state from stored bars (warm-up from Parquet), restore phases from SQLite; cold start to ready in seconds |
| Malformed provider payload | Logged with the raw payload saved; the item is skipped; never crashes the ingest task |
| Language-model call fails or cap reached | Fall back to rule labels; confidence reduced; no retry storm |
