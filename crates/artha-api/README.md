# artha-api

axum REST and WebSocket server over the run driver, the OpenAPI document and the embedded console. Every
body carries `meta.synthetic = true`: Phase 1 runs on the synthetic market only, with no live trading.

## Public surface

- `AppState::new(ServerOptions, RunDefaults)`, `router(state)`, `serve(listener, state, shutdown)`,
  `check_bind(addr, &ServerConfig)` (loopback only unless `allow_remote` and a non-empty `access_token`).
- `routes::*`: every endpoint of docs/04 under `/api/v1`, wrapped in `Envelope { data, meta }`; errors
  as `ErrorBody` with the codes of docs/04 §1 (`error::ApiError`). The extractors in `extract` answer
  malformed bodies (422), queries and paths (400) with the same envelope.
- `driver`: one `ActiveRun` per paper run. A thread owns the `PaperSession`, applies clock commands
  (pause, step minute/scan/bucket/session, play at 1/10/60/300/600×, unpaced), queues kernel commands,
  publishes an `ArcSwap<Snapshot>` every 50 ms and batches events to the store writer. The `BarCache`
  also records each session's volatility context (`rvpace::DayVol`, last 64 days); `next_client_ref()`
  makes the `mo-<n>` reference of a manual order.
- `hub`: broadcast task with per-channel `seq`, throttles (clock 100 ms, portfolio and quotes 250 ms,
  symbol 500 ms), snapshot on subscribe, and a bounded queue per client; a full queue drops the client.
- `ws`: `/ws` with `subscribe`, `unsubscribe`, `ping`; heartbeat every 15 s.
- `backtest::BacktestPool` (worker threads, progress, `report.json` under `data_dir/runs/<id>/`),
  `regen::RegenCache` (bars of stored runs regenerated from seed and config), `store::StoreHandle`.
- `items`: wire wrappers that add `ticker` (and, for plans, the latest allocation's `qty`/`binding`) to
  core items (`PlanItem`, `OrderItem`, `FillItem`, `TradeItem`, `PositionItem`), `RunListItem` (with
  `net_pnl`, `trades`) and `ManualOrderAck` (with `client_ref`). `rvpace`: the `rv_pace` series.
- `stage_times`: a `tracing` layer (`layer()`) that times the engine's stage spans into a process-wide table (`global().table()` → `StageTiming` rows, in pipeline order); `/metrics` serves it as `stages` and `artha backtest --timing` prints it. Each paper step and backtest seed runs inside a `run` span (run id, seed).
- `methods` (WP-46a): `parse_set`, `parse_sweep`, `grid` (at most `MAX_SWEEP_POINTS = 64`), `only_strategies`,
  `apply_to_section`, `settable_keys` — `--set`/`--sweep`/`--strategies` by dotted key with near-match errors
  (docs/11 §8.1). `backtest::{run_sweep, compare_reports, reproduce, report_configs}`, `SweepSummary`,
  `SweepPoint`; the routes `GET /backtests/compare`, `GET /backtests/sweeps/{id}`, `GET /config/keys`.
- `cases` (WP-46a, docs/11 §10): the case library. `file` (`CaseFile`, `RunSpec`, `Expect`, `load_dir`),
  `runner` (`execute`, `run_case`, `run_all`, stored hashes), `rows` (`RunRecord`, the 24 row kinds),
  `matcher` (dotted keys, also keys that contain dots; `EPS = 5e-7`; the reserved `at` key),
  `unit::REGISTRY` (the unit cases), `catalogue` (`members`, `check_with`, `load_excuses` for
  `cases/uncovered.toml`, `is_enum_member`), `doc` (the generated example pages: blocks, catalogue,
  path charts) and `steps` (WP-46b: the "what happens" lines and the risk-check tables of a block). Routes `GET /cases`,
  `GET /cases/{id}`, `POST /cases/{id}/run`. Every list route takes `offset` and returns `meta.total`.
- `openapi::document()`: the utoipa document committed as `web/openapi.json` (`artha openapi --check`).
- `console` (feature `console`, default): web/dist embedded with SPA fallback; `assets/` cached as
  immutable, the rest `no-cache`; a plain "console not built" page when web/dist is absent. `build.rs`
  makes cargo recompile the crate when web/dist appears or changes (rust-embed embeds it at compile time).

## Dependencies

`artha-core`, `artha-engine`, `artha-store`, `artha-eval`, `artha-strategy`, `siddhi-features`, and
`artha-market` at run time (bar regeneration for stored runs); `artha-exec`, `artha-portfolio`,
`artha-risk`, `siddhi-models` and `artha-core`'s `samples` feature for the unit cases; tokio, axum, tower-http, utoipa,
arc-swap, parking_lot; rust-embed and mime_guess behind `console`.

## Invariants

- Handlers never lock the kernel: they read the latest snapshot, the bar cache or the store, and send
  commands to the driver over a channel (`202` with `applies_after`).
- No bar, halt end or truth is served beyond the run's virtual clock; truth of an open day needs
  `reveal=true`, which is recorded in the run's meta (in memory only).
- A client's `seq` on a channel increases by one per frame; a snapshot repeats the current number.
- Only shell crates use tokio, sockets, files or the wall clock; the driver's pacing is the only sleep.
- Cross-crate types live in `artha-core`; store types are mirrored as DTOs only for the schema.
- Every public item has a one-line doc comment.

## Readings of the spec

- The backtest `config_hash` is the run config hash with `seed = 0`, shared by every seed.
- Stopping a paper run marks it `interrupted`; a finished one is `completed` or `halted`.
- Metrics carry per-step timings (p50/p99) and events per second; per-stage timings are not split out.
- A case's `burn_in_sessions` defaults to 0 (the run default is 20): a case states what it learns from.
- A `[control]` table merges over `[run]` key by key; a scalar or array replaces, so a control that
  restores a default must state it (`set = { "strategies.max_live_shadow" = 400 }`).

## How to test

```bash
cargo test -p artha-api   # unit tests; tests/rest.rs (every endpoint validated against the schema),
                          # console.rs (the WP-33 console needs, one test per item),
                          # clock.rs, ws.rs (order, gap recovery, slow client), determinism.rs,
                          # methods.rs (--set, sweeps, compare, reproduce),
                          # library.rs (catalogue completeness, shows links),
                          # example_pages.rs (one block per case, no orphans)
cargo test -p artha       # CLI: backtest report, start-up < 3 s, bind refusal, openapi --check
make contracts determinism cases        # cases includes case-docs-check (pages current)
make case-docs                          # regenerate docs/examples and docs/assets/cases after a change
```
