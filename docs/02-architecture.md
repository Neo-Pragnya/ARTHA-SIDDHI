# 02 — Architecture

## 1. Shape

One Rust process and one static web bundle. Inside the process, a deterministic kernel does all deciding; an async shell around it feeds it market events, persists what it emits and serves the console.

```mermaid
flowchart TB
    subgraph shell[Async shell]
        P[Market provider<br/>mock · replay · live]
        C[Clock<br/>virtual · real]
        ST[(SQLite)]
        API[REST + WebSocket<br/>static console]
    end
    subgraph kernel[Deterministic kernel — no I/O, no async, no wall clock]
        F[Features] --> S[Screener]
        S --> I[Inference]
        I --> G[Strategies → plans]
        G --> A[Allocator + sizing]
        A --> R[Risk gate]
        R --> X[Order manager]
        X --> B[Broker<br/>paper simulator]
        B --> L[Ledger + positions]
        L --> A
        L --> E[Evaluation]
    end
    P -->|bars, quotes, halts, catalysts| kernel
    C --> kernel
    kernel -->|output events| ST
    kernel -->|output events| API
    API -->|commands| kernel
```

The paper broker lives inside the kernel because its fills are a pure function of market events. A real broker adapter (Phase 2) lives in the shell and returns fills to the kernel as input events; the kernel does not change.

The same shape as an animated flow: the packets show what travels along each arrow.

![Animated architecture flow: market provider and clock feed the deterministic kernel (features and inference, plans and the risk gate, broker and ledger); the kernel's events go to the SQLite store, the REST and WebSocket API and the console](assets/flows/system-architecture.svg#gh-light-mode-only)
![Animated architecture flow: market provider and clock feed the deterministic kernel (features and inference, plans and the risk gate, broker and ledger); the kernel's events go to the SQLite store, the REST and WebSocket API and the console](assets/flows/system-architecture.dark.svg#gh-dark-mode-only)

## 2. Workspace

```
ARTHA-SIDDHI/
  Cargo.toml                 workspace, shared dependency versions, lints
  crates/
    artha-core/              ids, time, money, domain types, events, errors, policy types, Clock and Calendar traits   (no I/O)
    siddhi-features/         streaming indicators, bar aggregation, feature assembly                                   (pure)
    siddhi-models/           volatility forecasts, regime model, barrier probabilities, calibration, resampling        (pure)
    siddhi-patterns/         intraday and multi-day pattern hypotheses, pump-pattern flag                               (pure)
    artha-market/            provider trait, synthetic market, scenarios, truth labels, calendar data
    artha-screener/          eligibility, ranking, candidates                                                           (pure)
    artha-strategy/          strategy trait, registry, playbooks                                                        (pure)
    artha-portfolio/         ledger, positions, buckets, sizing, allocator                                              (pure)
    artha-risk/              risk gate, limits, kill switch                                                             (pure)
    artha-exec/              broker trait, order state machine, paper broker and fill model                             (pure)
    artha-eval/              trade and run metrics, attribution, calibration and truth reports                          (pure)
    artha-engine/            the kernel: wiring, scheduling by virtual time, run and backtest drivers
    artha-store/             SQLite persistence
    artha-api/               axum REST, WebSocket, OpenAPI document, embedded console
  bins/
    artha/                   command-line entry: serve, backtest, compare, reproduce, gen, report, case, openapi
  web/                       the console (doc 12)
  website/                   the documentation site
  docs/                      this specification
  config/                    default configuration (TOML): artha, market, policy, strategies, siddhi, screener
  cases/                     the case library: one TOML file and one stored-hash file per case (11 §10)
  tools/                     codemap.py (CODEMAP.md)
```

### Dependency rule

```
artha-core
  ← siddhi-features ← siddhi-models ← siddhi-patterns
  ← artha-market
  ← artha-screener, artha-strategy, artha-portfolio, artha-risk, artha-exec, artha-eval
  ← artha-engine ← artha-store ← artha-api ← bins/artha
```

- Every crate depends on `artha-core`. A pure crate may depend on a pure crate to its left on the same line; it never depends on `artha-engine`, `artha-store` or `artha-api`.
- `siddhi-*` crates never depend on `artha-*` crates other than `artha-core`. This keeps the intelligence reusable.
- `artha-market` is used by the engine at run time and by other crates **only as a dev-dependency** (to generate test data). One exception: `artha-api` regenerates the bars, catalysts and halts of a run from its seed (bars are not stored), through `artha_engine::market_for` with truth generation disabled, and cuts them at the run's clock.
- Only `artha-store`, `artha-api` and `bins/artha` may use `tokio`, files, sockets or the wall clock.
- Cross-crate types live in `artha-core`. If two crates need a type, it moves to core; crates do not re-export each other's types.

## 3. The kernel

```rust
pub struct Kernel { /* all run state */ }

impl Kernel {
    pub fn new(cfg: RunConfig, universe: Universe, warmup: WarmupData) -> Result<Self, CoreError>;
    /// Advance by one input event. Output events are appended to `out` in a fixed order.
    pub fn step(&mut self, input: &InputEvent, out: &mut Vec<OutputEvent>);
    /// Read-only view for queries (API snapshots, tests).
    pub fn view(&self) -> KernelView<'_>;
}
```

Rules:

1. `step` is the only way state changes. It reads no clock, no file, no random source other than generators seeded from `RunConfig.seed` and addressed by stable keys.
2. Input events arrive in non-decreasing time order. Ties are ordered by `(ts, kind rank, symbol_id)`; the rank order is fixed in [03 §8](03-contracts.md).
3. Within one `step`, stages run in pipeline order (§4). Output order is therefore fixed.
4. Collections that are iterated to produce output are ordered (`BTreeMap`, sorted `Vec`, index by `SymbolId`). No `HashMap` iteration reaches an output.
5. Identifiers created inside the kernel are sequence numbers per run, never time- or random-based.
6. Floating point: no parallel reductions, no fast-math; sums run in a fixed order. Ledger arithmetic is integer.
7. The kernel never panics on market data. Invalid input becomes a `DataFault` output event and is skipped.

The determinism test ([13 §3](13-testing-and-gates.md)) runs the same configuration twice and compares a hash of the full output stream.

## 4. Pipeline stages and their cadence

A minute bar close for the whole universe is delivered as one `InputEvent::MinuteClose` batch.

| # | Stage | Runs | Input | Output events |
|---|---|---|---|---|
| 1 | Broker simulation | every minute close | bars, quotes, halts, working orders | `OrderUpdated`, `Fill` |
| 2 | Ledger and positions | on each fill; settlement at session open | fills | `LedgerEntry`, `PositionUpdated`, `PortfolioSnapshot` |
| 3 | Position management | every minute close | open positions, features | exit `OrderIntent` (time stop, session end at `flat_by`, invalidation one minute after the scan that saw it; `BucketEnd` is unused in Phase 1, see [08 §2](08-strategies-and-plans.md) rule 2) |
| 4 | Features | every minute close; 5- and 15-minute aggregates on their boundaries; daily at session close | bars | `FeaturesUpdated` (to subscribers only) |
| 5 | Screener | focused scan every 5 completed regular minutes (`artha_engine::SCAN_INTERVAL_MIN`, not configurable) and at each bucket start inside the regular session; daily ranking at close | features | `ScreenerUpdated` |
| 6 | Inference | on scan, for candidates and held symbols; market regime daily and at each scan | features, model state | `InferenceUpdated` |
| 7 | Strategies | on scan, per candidate and eligible strategy | features, inference, bucket | `PlanProposed` or `Abstained` |
| 8 | Allocation and sizing | on scan, over all live proposals | plans, portfolio | `AllocationDecided` |
| 9 | Risk gate | per sized plan and per manual order | allocation, portfolio, limits | `RiskDecided` |
| 10 | Order manager | per approved decision | decision | `OrderIntent` → broker |
| 11 | Evaluation | on position close; summary at session close | trades | `TradeClosed`, `EvaluationUpdated` |

Stage 1 runs before stage 7 so that an order created in this step can fill no earlier than the next bar. That is the look-ahead barrier for execution.

One minute close, stage by stage, as the kernel runs it.

![Animated flow of one minute close inside Kernel::step: broker, ledger, positions, features, screener, inference, strategies, allocation, risk gate (or rejected), orders, then evaluation; new orders can fill no earlier than the next minute close](assets/flows/minute-close.svg#gh-light-mode-only)
![Animated flow of one minute close inside Kernel::step: broker, ledger, positions, features, screener, inference, strategies, allocation, risk gate (or rejected), orders, then evaluation; new orders can fill no earlier than the next minute close](assets/flows/minute-close.dark.svg#gh-dark-mode-only)

## 5. Run modes

| Mode | Provider | Clock | Broker | Use |
|---|---|---|---|---|
| `paper` (Phase 1) | synthetic | virtual, paced (pause, step, 1×–600×, max) | simulator | Interactive session in the console |
| `backtest` (Phase 1) | synthetic | virtual, unpaced | simulator | Headless, many seeds, reports |
| `replay` (Phase 2) | recorded payloads | virtual | simulator | Reproducing a real day |
| `paper-broker` (Phase 2) | live data | real | vendor paper account | Reconciliation practice |
| `live` | — | — | — | Refused by the engine in this code base (`Environment::Live` returns an error) |

The driver for `paper` is a task that owns the kernel, pulls the next batch from the provider when the virtual clock allows it, calls `step`, and hands output events to the store writer and the broadcast hub. The driver for `backtest` is a plain loop on a blocking thread.

Both run modes drive the same kernel; only the driver around it differs.

![Animated flow: configuration and seed define a synthetic market; the paper driver and the backtest driver both call the same Kernel::step; paper output goes to the store and console, backtest output to a report](assets/flows/paper-and-backtest.svg#gh-light-mode-only)
![Animated flow: configuration and seed define a synthetic market; the paper driver and the backtest driver both call the same Kernel::step; paper output goes to the store and console, backtest output to a report](assets/flows/paper-and-backtest.dark.svg#gh-dark-mode-only)

## 6. Shell concurrency

```
task                          owns / does                                      channel
────────────────────────────  ───────────────────────────────────────────────  ─────────────────────────────
run driver (1 per active run)  the Kernel; applies commands between steps       commands: mpsc → driver
store writer (1)               the SQLite write connection                      output events: bounded mpsc (never dropped; back-pressures the driver)
broadcast hub (1)              per-channel latest snapshot + sequence numbers   output events: broadcast → WebSocket clients (laggards dropped, recover by snapshot)
API handlers                   read connections; kernel snapshots               read: RwLock'd published snapshots (ArcSwap), never the kernel itself
backtest workers (N)           one Kernel each, blocking thread pool            results → store writer
```

- One active paper run at a time in Phase 1; any number of stored runs.
- API reads never block the driver: after each step the driver publishes an immutable snapshot (`Arc`) of the views the console needs.
- Commands (clock control, manual order, cancel, kill switch) are queued and applied at the next step boundary, so they have a defined place in the event order and are recorded as input events.

## 7. Time

- All stored and transmitted times are UTC. `Ts` is epoch milliseconds.
- The trading calendar is America/New_York: regular session 09:30–16:00, pre-market from 07:00 (synthetic), early closes and holidays from a built-in table for 2024–2027.
- A bar's `ts` is its **open** time. A minute bar with `ts = 09:30:00` becomes available at 09:31:00.
- `availability time` is carried by every derived value (`as_of`).
- Virtual time advances only by events. Pausing stops the driver from pulling the next batch.

## 8. Storage

SQLite in write-ahead-log mode, one writer. Tables are listed in [03 §10](03-contracts.md). What is stored: runs and their configuration, output events worth keeping (plans, decisions, orders, fills, ledger entries, trades, evaluation, daily inference and screener snapshots), backtest reports, policies.

What is **not** stored in Phase 1: bars and quotes. A run's market is a pure function of `(market configuration, seed)`. For the active run the API serves bars from the kernel's retained history; for a stored run it regenerates the market from the seed on demand and caches it. This is the reason a 200-symbol, 60-day run leaves a database of a few megabytes.

Run artefacts that are large (full output-event stream for a determinism check, backtest report JSON) go to `data/runs/<run_id>/`.

## 9. Configuration

Layered TOML in `config/` with environment overrides (`ARTHA__SECTION__KEY`):

| File | Holds |
|---|---|
| `artha.toml` | server bind address, data directory, logging |
| `market.toml` | synthetic universe size, archetype mix, start date, warm-up days, scenario mix |
| `policy.toml` | risk limits, buckets, sizing, costs — the versioned `Policy` ([09](09-portfolio-and-risk.md)) |
| `strategies.toml` | enabled strategies and their parameters ([08](08-strategies-and-plans.md)) |
| `siddhi.toml` | model parameters and calibration settings ([07](07-siddhi-inference.md)) |
| `screener.toml` | eligibility thresholds, score weights, tag levels, list sizes ([06 §6](06-features-and-screener.md)) |

The full resolved configuration is stored with each run and hashed into `RunConfig.config_hash`. Changing any value yields a new hash; results from different hashes are never merged silently.

## 10. Performance budgets

Measured with `criterion` on the development machine; a regression of more than 20% fails the benchmark check.

| Path | Budget |
|---|---|
| One minute close, 200 symbols, features only | ≤ 150 µs |
| One minute close including a focused scan (screener + inference + strategies for 20 candidates) | ≤ 5 ms |
| Backtest, 200 symbols × 60 sessions, single thread | ≤ 20 s (≥ 1,000 sessions·symbols per second) |
| Burn-in, 20 sessions × 200 symbols (learning only, outputs dropped; [11 §8](11-evaluation-and-backtest.md)) | ≤ 4 s |
| Generate one synthetic session, 200 symbols | ≤ 40 ms |
| Kernel step → WebSocket frame written | ≤ 10 ms at the 99th percentile |
| REST snapshot endpoints | ≤ 20 ms |
| Console: one update → paint | within one animation frame; ≤ 16 ms scripting per frame at 600× |
| Memory, 200 symbols, 22 days of minute history, one backtest worker | ≤ 400 MB |

**Memory (WP-44).** The warm-up is streamed: `SyntheticMarket::warmup_streamed` hands each warm-up session's minute bars to a sink (`WarmupSink`) and drops them, and `Kernel::from_streamed_warmup` feeds them to the features and models as they come, so a worker never holds the 22 sessions of minute history at once. The output is bit-identical to the whole warm-up (the engine example's hash and `make determinism` unchanged). Measured with `/usr/bin/time -l` on the development machine (macOS; "peak memory footprint", with maximum resident set size in brackets), 200 symbols × 60 sessions, three runs each:

| What | Before | After |
|---|---|---|
| Engine example `backtest_budget 200 60` | 405.2 MB (465.2 MB) | 277.6 / 223.9 / 305.9 MB (324.8 / 269.1 / 351.0 MB) |
| `artha backtest`, 1 worker, seed 7 | 407.2 MB (472.9 MB) | 195.1 / 195.2 / 195.4 MB (277.1 / 277.3 / 279.4 MB) |

The budget is per backtest worker: 2 workers 405.7 MB, 4 workers 818.1 MB, 5 workers 948.1 MB footprint. `artha backtest` prints the expected peak, `workers × expected_worker_memory_mb(symbols)` with `expected_worker_memory_mb(s) = 60 + s·4/5` MB (220 MB for 200 symbols). The API's chart history (`RegenData`) still uses the whole warm-up.

**Burn-in 20 and the outcome rows (WP-47).** With the burn-in default at 20 sessions the engine example measured, twice: burn-in 1.78 / 1.73 s (budget 4 s; ready kernel 3.05 / 3.00 s, 1.27 s without burn-in); backtest 200 × 60 single thread 14.04 / 14.05 s (budget 20 s; 855 reported session·symbols per second, 1,140 counting the 80 simulated sessions); maximum resident set size 246 / 325 MB. The warm-up stays streamed through burn-in: burn-in sessions are stepped like reported ones and keep no minute bars beyond the features' retention. Outcome estimate (criterion, docs/07 §6.3): typical 2.30–2.46 ms (budget 4 ms), full session wide 7.15–7.59 ms (8 ms); conditional entry model typical 2.17–2.27 ms, full session wide 7.78–8.29 ms over five runs (8 ms), at the budget line; at equal drift the conditional model costs about 2 % more than the immediate one (7.72 against 7.58 ms), the rest is the bench plan's lower mean drift. The default model is `immediate`.

## 11. Failure behaviour

| Failure | Behaviour |
|---|---|
| Missing, duplicate or out-of-order bar | `DataFault` event; the bar is skipped or de-duplicated; features for that symbol are marked stale until `stale_after` clean bars |
| Stale quote or feature at decision time | Risk gate rejects with `StaleData`; no order |
| Ledger invariant broken | Kill switch engages, run status becomes `Halted`, reason recorded |
| Unknown order state (Phase 2 brokers) | No new orders for that symbol until reconciled |
| Store writer falls behind | The driver waits; events are never dropped |
| Slow WebSocket client | Dropped from broadcast; reconnects and receives snapshots |
| Process restart during a paper run | The run is reloaded as `Interrupted`; it can be re-run from its seed to the same point, because it is deterministic |

## 12. Observability

- `tracing` spans: a `run` span (run id, seed) around every step of a paper run and every backtest seed, and inside it one debug-level span per kernel stage (target `artha_engine::stage`: `session_open`, `broker`, `manage`, `features`, `screen`, `infer`, `propose`, `allocate`, `gate`, `checkpoints`, `limits`, `session_close`). Output events are logged at target `artha_engine::event`: the decision chain (plans, abstentions, allocations, risk decisions, orders, fills, trades, resolutions, kill switch, data faults) at debug, the rest at trace, each with `seq`, `ts`, `kind` and the body as JSON. Plan and symbol identifiers are in those bodies, not in span fields. JSON logs go to `data/logs/artha.log`; `RUST_LOG=info,artha_engine::event=debug` turns the event lines on. Logging has no effect on output.
- Stage spans are timed whatever the log level (`artha_api::stage_times`). `/api/v1/metrics` gives step p50 and p99, `stages` (count, total, p50, p99 per stage), events per second, queue depth, WebSocket clients and store lag; `artha backtest --timing` prints the stage table.
- Every output event carries the versions that produced it: `policy_version`, `strategy_version`, `model_version`, `feature_schema`.

## 13. Security in Phase 1

- Binds to `127.0.0.1` by default. No authentication; the API refuses to bind to another address unless `server.allow_remote = true` and an access token is configured.
- No secrets exist in Phase 1. Phase 2 secrets come only from the environment and are never logged, stored in a run, or sent to the browser.
- Catalyst text is untrusted data: rendered as text, never as HTML.
