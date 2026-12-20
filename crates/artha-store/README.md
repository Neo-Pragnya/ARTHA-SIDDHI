# artha-store

SQLite persistence of runs, output events, truth and backtest reports (docs/03 §10, docs/02 §8). Synchronous (rusqlite, bundled SQLite, WAL).

## Public surface

- `Writer::open(path)` — the one write connection; creates the file, sets WAL, applies embedded migrations (`migrations/*.sql`; 0002 adds `runs.burn_in`, set by `BurnInDone` under every retention; 0003 adds `runs.truth_revealed`). Run it on a dedicated thread.
  - `apply(&run, &[OutputEvent]) -> ApplyStats` — one transaction per batch: routes each body to its table, sets `runs.last_seq` / `clock_ms`, adds one to `sessions_done` per `SessionSummary`, thins `portfolio`. Events with `seq <= last_seq` are skipped (replays are harmless).
  - `create_run`, `set_run_status`, `set_run_label`, `set_truth_revealed`, `delete_run`, `set_retention` (`Retention::Full` keeps every event; the default for a backtest keeps trades, summaries and session-close portfolio rows, and `artha backtest --keep-events` sets `Full`).
  - `put_truth`, `put_report`, `delete_report(id, with_runs)`, `reader()`.
- `Reader::open(path)` — a read-only connection (one per thread; `Send`, not `Sync`).
  - Runs and reports: `run`, `runs(RunFilter, Page)`, `report`, `reports(Page)`.
  - Trading: `plans(PlanFilter)` (`day` = America/New_York calendar day of `created_ms`), `latest_allocations(&[PlanId])`, `plan`, `plan_trail` → `PlanTrail`, `plans_all`, `abstentions(AbstentionFilter)` (`day` on `ts_ms` = `as_of`), `decisions(DecisionFilter)`, `orders(OrderFilter)`, `order` → `OrderDetail`, `fills`, `fills_filtered(FillFilter)` (symbol), `ledger(LedgerFilter)`, `positions`, `trades(TradeFilter)` (symbol too), `trades_all`, `resolutions_all`, `strategy_counts`.
  - Series: `portfolio_latest`, `portfolio_history(TimeRange, PortfolioEvery)`, `screener_at(Option<Ts>)` → `ScreenerScan`, `screener_times`, `regime_latest`, `regime_history`, `inference_latest`, `inference_history`, `faults`, `summaries` → `DaySummary`, `summary_latest` (one row, latest day).
  - Truth (shell only): `truth`, `truth_symbol`, `truth_days`.
- `Page { limit, cursor }` / `Paged<T> { items, next_cursor }` — limit defaults to 50, clamped to 1..=500; lists are newest first (largest key first), series oldest first.
- `StoreError` (into `CoreError`: `NotFound` → `not_found`, `InvalidCursor` → `bad_request`, others → `Store`).

## Routing (docs/03 §10)

| Body | Table |
|---|---|
| `PlanProposed` / `PlanStatusChanged` | `plans` (status column and the JSON's `status` updated) |
| `Abstained`, `AllocationDecided`, `RiskDecided`, `OrderUpdated`, `Filled`, `Ledger` | own table (orders upserted) |
| `PositionUpdated` | `positions` (qty 0 deletes the row) |
| `TradeClosed`, `PlanResolved`, `SessionSummary` | `trades`, `resolutions`, `summaries` |
| `Portfolio` | `portfolio`: first snapshot of each 5-minute bucket, plus the session-close snapshot (`at_close = 1`) |
| `ScreenerUpdated`, `RegimeUpdated`, `InferenceUpdated`, `DataFault` | `screener` (by event ts), `regimes`, `inference`, `faults` (whole event) |
| `IntentCreated`, `BucketChanged`, `KillSwitchChanged` | not stored |

Backtest runs default to `Retention::Summary`: only `trades`, `summaries`, session-close `portfolio` rows and `runs`.

## Invariants

- One writer per file; readers never block it and see only whole committed batches.
- Cursors are opaque (hex of `list:key`) and are refused by any other list.
- Truth is written and read by the shell only; nothing here is called by the kernel.
- Only shell crates may use files; cross-crate domain types live in `artha-core`.

## How to test

`cargo test -p artha-store` (round trips, pagination property test, retention, durability, concurrency); `cargo test --release -p artha-store --test durability -- --nocapture` prints the 5,000-event batch time; `cargo bench -p artha-store --bench write_batch`.
