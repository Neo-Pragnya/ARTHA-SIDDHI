# 07 — Rust backend

Implementation design for the backend described in [doc 06](06-system-architecture.md). Code blocks are design sketches that fix the interfaces; they are not compiled code.

## 1. Workspace

A Cargo workspace. Crates are split so that everything analytical is pure and testable without a network or a runtime.

```
volradar/
  Cargo.toml                 workspace
  crates/
    vr-core/                 domain types, events, Clock trait, errors          (no I/O)
    vr-indicators/           streaming indicators and feature assembly          (no I/O, no async)
    vr-options/              pricers, IV solver, surface metrics                (no I/O, no async)
    vr-detect/               pump score, phase tracker, dump warning, options signals, alert rule evaluation
    vr-news/                 normalise, dedupe, link, classify, score; TextLabeler trait
    vr-providers/            provider traits + live adapters (stocks, options, news, EDGAR, halts, short data)
    vr-mock/                 scenario generator and replay provider
    vr-store/                SQLite and Parquet persistence behind a Storage trait
    vr-pipeline/             wiring: channels, tasks, funnel management, scheduler
    vr-api/                  axum REST + WebSocket + embedded static UI
    vr-backtest/             replay harness, labelling, metrics
  bins/
    volradar/                the server
    vr-cli/                  gen-mock, backfill, scan, replay, backtest, record
  web/                       the JavaScript frontend (doc 08)
  data/                      runtime data (ignored by version control)
```

Dependency direction: `core ← indicators, options ← detect, news ← providers, mock, store ← pipeline ← api ← bins`. The analytical crates (`core`, `indicators`, `options`, `detect`) have no async code and no I/O; only `providers`, `mock`, `store`, `pipeline` and `api` touch the runtime.

## 2. Libraries

| Need | Crate | Note |
|---|---|---|
| Async runtime | `tokio` | Multi-threaded scheduler |
| HTTP server, WebSocket | `axum`, `tower-http` | Compression, CORS for dev, static files |
| HTTP client | `reqwest` | With gzip and connection pooling |
| WebSocket client | `tokio-tungstenite` | Vendor streams |
| Serialisation | `serde`, `serde_json` | |
| SQLite | `sqlx` (sqlite feature) | Compile-time checked queries, migrations |
| Parquet / columnar | `arrow`, `parquet`; `duckdb` for research queries | `polars` optional for backtest dataframes |
| Time | `chrono`, `chrono-tz` | US Eastern session handling |
| Statistics | `statrs` | Normal CDF and density |
| Rate limiting | `governor` | One limiter per provider |
| Caching | `moka` | HTTP response and label caches |
| Feeds and HTML | `feed-rs`, `scraper` | RSS/Atom, release text extraction |
| Random and distributions | `rand`, `rand_distr`, `rand_chacha` | Seeded, reproducible mock data |
| Config | `figment` | File + environment layering |
| CLI | `clap` | |
| Errors | `thiserror` in libraries, `anyhow` in binaries | |
| Logging and metrics | `tracing`, `tracing-subscriber`, `metrics` | |
| OpenAPI | `utoipa` | Generates the spec the frontend types come from |
| Static embedding | `rust-embed` | UI bundle inside the binary |
| Testing | `proptest`, `insta`, `criterion`, `wiremock` | Property, snapshot, benchmark, HTTP stubs |
| Local sentiment model (optional) | `ort` | ONNX Runtime |

**Indicators are implemented in-house**, not taken from a technical-analysis crate. The set is small, the streaming state and warm-up semantics must be exact and uniform, and several (Yang–Zhang, time-of-day RVOL, float rotation) are not in the common crates. An existing crate such as `ta` or `yata` is used in tests as an independent cross-check for the standard ones.

**Numeric type:** `f64` for all analytics. Prices arrive as decimals and are stored as received; no money is moved, so decimal arithmetic is not needed in the compute path.

## 3. Core types

```rust
pub struct Symbol(Arc<str>);

pub enum Timeframe { M1, M5, D1 }

pub struct Bar {
    pub ts: DateTime<Utc>,        // bar open time
    pub open: f64, pub high: f64, pub low: f64, pub close: f64,
    pub volume: f64,
    pub vwap: Option<f64>,
    pub trades: Option<u32>,
    pub session: Session,         // Pre | Regular | Post
}

pub struct OptionContract {
    pub underlying: Symbol,
    pub expiry: NaiveDate,
    pub strike: f64,
    pub right: Right,             // Call | Put
}

pub struct OptionQuote {
    pub contract: OptionContract,
    pub bid: f64, pub ask: f64, pub last: Option<f64>,
    pub volume: u32, pub open_interest: u32,
}

pub struct Signal {
    pub id: Ulid,
    pub symbol: Symbol,
    pub ts: DateTime<Utc>,
    pub kind: SignalKind,         // PumpScore, PhaseChange, DumpWarning, IvRich, ...
    pub score: Option<f64>,
    pub confidence: f64,
    pub evidence: Vec<Evidence>,  // feature name, raw value, normalised value, weight, missing?
    pub detector_version: u32,
}

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
    async fn sleep_until(&self, t: DateTime<Utc>);
}
```

`Evidence` is first-class: every signal carries its own explanation, and the UI renders it without recomputing anything.

## 4. Indicators

```rust
pub trait Indicator {
    type Input;
    type Output;
    /// Feed one input. Returns None until warm-up is complete.
    fn update(&mut self, input: &Self::Input) -> Option<Self::Output>;
    fn warmup(&self) -> usize;
    fn reset(&mut self);
}
```

- Every indicator is a small state machine with O(1) update: rolling sums, a ring buffer, or exponential state. No recomputation over the window.
- **Batch is defined as folding the stream**: `fn batch<I: Indicator>(ind: I, inputs: &[I::Input]) -> Vec<Option<I::Output>>`. There is exactly one implementation of each formula, so backtest and live cannot diverge.
- Rolling minimum/maximum use a monotonic deque; rolling median (for robust z-scores) uses two heaps or an order-statistic buffer.
- Each indicator has: a golden test against hand-computed or independently computed values; a property test that streaming equals a naive recomputation on random input; a test for NaN, zero-volume and zero-range bars.

```rust
pub struct SymbolState {
    daily: DailyIndicators,       // yz20, yz60, atr14, bb20, kc20, squeeze, rvol20, zscore60, ...
    intraday: IntradayIndicators, // vwap, atr14_5m, rvol_tod, rv_5m, exhaustion detector, ...
    volume_profile: TodProfile,   // 20-day cumulative volume by minute-of-session
    reference: ReferenceData,     // float, market cap, venue, listing date, as-of dates
}

impl SymbolState {
    pub fn on_bar(&mut self, tf: Timeframe, bar: &Bar) -> Option<FeatureVector>;
}
```

`FeatureVector` is a flat struct of `Option<f64>` fields. `None` means "not available", which the detectors treat as missing (doc 03 §6), never as zero.

## 5. Options

```rust
pub trait Pricer {
    fn price(&self, c: &OptionContract, s: f64, vol: f64, r: f64, q: f64, t: f64) -> f64;
    fn greeks(&self, c: &OptionContract, s: f64, vol: f64, r: f64, q: f64, t: f64) -> Greeks;
}
pub struct BlackScholes;          // surface construction, OTM contracts
pub struct BinomialCrr { steps: usize }   // American, ITM and dividend cases

pub fn implied_vol(p: &impl Pricer, quote_mid: f64, /* ... */) -> Result<f64, IvError>;
pub fn build_surface(chain: &[OptionQuote], spot: f64, rates: &RateCurve, now: DateTime<Utc>) -> Surface;
pub fn metrics(surface: &Surface, history: &IvHistory, hv: &RealisedVol) -> VolMetrics;
```

The chain solve is embarrassingly parallel; `rayon` across contracts is available but unnecessary at the planned scale.

## 6. Providers

```rust
#[async_trait]
pub trait MarketDataProvider: Send + Sync {
    async fn daily_bars_all(&self, date: NaiveDate) -> Result<Vec<(Symbol, Bar)>>;       // whole market, one call
    async fn bars(&self, sym: &Symbol, tf: Timeframe, range: TimeRange) -> Result<Vec<Bar>>;
    async fn subscribe_bars(&self, syms: &[Symbol], tf: Timeframe) -> Result<BarStream>; // stream or poller
    fn capabilities(&self) -> MarketCaps;   // delay, session coverage, venue coverage, limits
}

#[async_trait]
pub trait OptionsProvider: Send + Sync {
    async fn chain(&self, underlying: &Symbol) -> Result<Vec<OptionQuote>>;
    fn capabilities(&self) -> OptionsCaps;
}

#[async_trait]
pub trait NewsProvider: Send + Sync {
    async fn poll(&self, since: DateTime<Utc>) -> Result<Vec<RawItem>>;                  // broad feed
    async fn for_symbol(&self, sym: &Symbol, range: TimeRange) -> Result<Vec<RawItem>>;  // targeted
}

#[async_trait]
pub trait ReferenceProvider: Send + Sync {
    async fn universe(&self) -> Result<Vec<SymbolInfo>>;
    async fn corporate_actions(&self, range: TimeRange) -> Result<Vec<CorporateAction>>;
}
```

- `capabilities()` lets the pipeline adapt: if the market provider reports a 15-minute delay, the UI shows the badge and intraday alerts are labelled delayed; if it lacks pre-market bars, pre-market features are marked missing.
- `subscribe_bars` hides whether the vendor offers a WebSocket or must be polled.
- Several `NewsProvider`s run side by side (EDGAR, halts, newswires, vendor news). A `CompositeProvider` handles fallback for market data.
- Each live adapter wraps its HTTP client with a rate limiter set to the plan's limit, a retry policy, and the usage ledger. `Recording<P>` is a decorator that writes raw payloads to disk around any provider.
- Adapters are thin: map the vendor's JSON to domain types. Vendor field names never leak past this crate.

## 7. Concurrency model

```
tokio tasks                                   channels
──────────────────────────────────────────    ─────────────────────────────────────────
market-ingest      (1 per provider stream)    → bars:     mpsc (bounded) to compute
options-poller     (interval, stage-2 list)   → chains:   mpsc (bounded) to compute
news-ingest        (1 per source)             → items:    mpsc (bounded) to catalyst
compute            (N shards by symbol hash)  → features: in-task call into detectors
catalyst           (1)                        → assess:   mpsc to compute shards
alerts             (1)                        ← signals:  broadcast
persist            (1 writer)                 ← all:      mpsc (bounded, never dropped)
api / ws clients   (1 per connection)         ← updates:  broadcast (lagging clients dropped)
scheduler          (1)                        cron-like, driven by Clock
```

- **Symbol state is owned by exactly one compute shard** (shard = hash(symbol) mod N). No locks on the hot path; indicators, detector and phase tracker for a symbol run sequentially in its shard.
- CPU-heavy batch work (daily scan, backfill, backtests) runs on a blocking thread pool so it cannot starve the async tasks.
- Back-pressure policy per channel is explicit: persistence blocks producers, UI broadcast drops laggards, snapshot channels keep only the latest.
- Graceful shutdown: stop ingest, drain channels, flush persistence, checkpoint phases.

## 8. Storage schema (SQLite)

```sql
CREATE TABLE symbols (
  symbol TEXT PRIMARY KEY, name TEXT, exchange TEXT, cik TEXT, kind TEXT,
  float_shares REAL, float_as_of TEXT, shares_out REAL, market_cap REAL,
  optionable INTEGER, listed_at TEXT, active INTEGER, updated_at TEXT
);
CREATE TABLE corporate_actions (symbol TEXT, ex_date TEXT, kind TEXT, ratio REAL,
  PRIMARY KEY (symbol, ex_date, kind));

CREATE TABLE signals (
  id TEXT PRIMARY KEY, symbol TEXT, ts TEXT, kind TEXT, score REAL, confidence REAL,
  phase TEXT, evidence_json TEXT, detector_version INTEGER
);
CREATE INDEX signals_symbol_ts ON signals(symbol, ts);

CREATE TABLE symbol_phase (symbol TEXT PRIMARY KEY, phase TEXT, entered_at TEXT,
  peak_price REAL, peak_score REAL, stage INTEGER, stage_reason TEXT);

CREATE TABLE news_items (
  id TEXT PRIMARY KEY, source TEXT, source_kind TEXT, url TEXT, url_hash TEXT UNIQUE,
  title TEXT, summary TEXT, published_at TEXT, fetched_at TEXT, simhash INTEGER,
  category TEXT, credibility REAL, materiality REAL, promo_score REAL, label_json TEXT
);
CREATE TABLE news_symbols (news_id TEXT, symbol TEXT, confidence REAL, PRIMARY KEY (news_id, symbol));

CREATE TABLE filings (accession TEXT PRIMARY KEY, cik TEXT, symbol TEXT, form TEXT, items TEXT,
  accepted_at TEXT, url TEXT, flags TEXT);
CREATE TABLE halts (symbol TEXT, halted_at TEXT, resumed_at TEXT, code TEXT,
  PRIMARY KEY (symbol, halted_at));

CREATE TABLE iv_history (symbol TEXT, date TEXT, iv30 REAL, iv60 REAL, iv90 REAL,
  hv20_yz REAL, hv20_cc REAL, rr25 REAL, fly25 REAL, term_slope REAL,
  PRIMARY KEY (symbol, date));

CREATE TABLE short_data (symbol TEXT, date TEXT, short_volume REAL, total_volume REAL,
  short_interest REAL, PRIMARY KEY (symbol, date));

CREATE TABLE alert_rules (id TEXT PRIMARY KEY, name TEXT, expr_json TEXT, channels TEXT, enabled INTEGER);
CREATE TABLE alerts (id TEXT PRIMARY KEY, rule_id TEXT, signal_id TEXT, ts TEXT, status TEXT);

CREATE TABLE watchlists (id TEXT PRIMARY KEY, name TEXT);
CREATE TABLE watchlist_items (watchlist_id TEXT, symbol TEXT, PRIMARY KEY (watchlist_id, symbol));

CREATE TABLE provider_usage (provider TEXT, day TEXT, calls INTEGER, errors INTEGER,
  tokens_in INTEGER, tokens_out INTEGER, est_cost_usd REAL, PRIMARY KEY (provider, day));
```

Bars and option snapshots live in Parquet (doc 06 §7), not here. Timestamps are stored as UTC ISO-8601 text.

## 9. Alert rules

Rules are data, not code. A rule is a small JSON expression tree evaluated against each signal:

```json
{ "all": [
    { "field": "kind", "eq": "PhaseChange" },
    { "field": "phase", "in": ["Pump", "Distribution"] },
    { "field": "confidence", "gte": 0.6 } ],
  "cooldown_minutes": 60, "channels": ["ui", "webhook:personal"] }
```

Because alerts subscribe to signals and phase transitions rather than raw bars, they fire once per event, with a per-symbol cooldown.

## 10. Configuration

One file with environment overrides. Secrets come only from the environment.

```toml
mode = "mock"                    # mock | replay | live
data_dir = "./data"

[server]
bind = "127.0.0.1:8080"

[funnel]
max_candidates = 300
max_active = 50
max_optionable = 100

[providers.market]
kind = "mock"                    # or a live adapter name; API key from the environment

[providers.options]
kind = "mock"

[providers.news]
sources = ["mock"]

[labeler]
kind = "rules"                   # rules | llm
daily_cap_usd = 0.50

[record]
enabled = false

[detector.pump.weights]
anomaly = 0.45
promotion = 0.30
catalyst = 0.25
```

Detector thresholds and weights are configuration so they can be tuned by backtest without recompiling; the active set is stamped on every signal as `detector_version`.

## 11. Command-line tool

| Command | Purpose |
|---|---|
| `vr-cli gen-mock --scenario pump_classic --seed 7 --days 30` | Generate synthetic fixtures with labels |
| `vr-cli backfill --from 2025-11-01 --timeframe 1d` | Load history into Parquet from the live provider |
| `vr-cli scan --date 2026-11-24` | Run the daily whole-market scan once and print the candidate list |
| `vr-cli replay --source data/raw/2026-11-20 --speed 60` | Replay a recorded day through the full pipeline |
| `vr-cli backtest --labels labels.csv --from … --to …` | Run detectors over history and report metrics (doc 03 §7) |
| `vr-cli record --date today` | Run live ingest only, recording raw payloads |

## 12. Build and quality gates

- `cargo fmt`, `cargo clippy -D warnings`, `cargo test` on every change.
- `cargo deny` for licence and advisory checks.
- Benchmarks (`criterion`) on indicator update, chain solve and daily scan, with a regression threshold.
- Release build with link-time optimisation; one static binary per target.
