# artha-engine

The kernel: wiring of the pipeline stages, scheduling by virtual time, run and backtest drivers.
Phase 1 runs on the synthetic market only; results are statements about the code and the generator.

## Public surface

- `Kernel::from_streamed_warmup(cfg, universe, |sink| market.warmup_streamed(sink))` (WP-44): the kernel feeds each
  warm-up session's minute bars to the features and models as the market generates them, so a worker never holds
  22 sessions of minute bars; output identical to `Kernel::new` with the whole warm-up. The backtest driver uses it.
  `expected_worker_memory_mb(symbols) = 60 + symbols·4/5`, printed by `artha backtest`.
- `Kernel::new(cfg, universe, warmup)` refuses `Environment::Live`; `step(&InputEvent, &mut Vec<OutputEvent>)`; `view() -> KernelView`.
- `KernelView`: read-only accessors (clock, bucket, features, inference, candidates, portfolio, orders, live plans, kill, trades, equity, resolutions, inference record, counts, summary, and the session's volatility context `sigma_open(s)` and `cum_share()` used by the API's `rv_pace` series). A manual order's `client_ref` is copied onto its `RiskDecision` and intents.
- `run_backtest(&cfg) -> RunOutcome`, `run_backtest_with(&cfg, sink)`, `run_market(&cfg, market, sink)`, `market_for(&cfg)`. `RunOutcome` carries the output hash, the truth kept beside the kernel, and `into_seed_run()` for `artha-eval`.
- `PaperSession::new(&cfg)`, `advance(StepUnit::{Event, Minute, Scan, Bucket, Session}, &mut out)`, `run_to_end`, `queue_command` (applied at the next step boundary), `view`, `output_hash`, `take_truth`.
- `OutputHasher`, `hash_events`: SHA-256 over the JSON of each output event followed by `\n`.
- `STAGE_TARGET` (`artha_engine::stage`) and `EVENT_TARGET` (`artha_engine::event`): every stage of a step runs in a debug span named after it (`session_open`, `broker`, `manage`, `features`, `screen`, `infer`, `propose`, `allocate`, `gate`, `checkpoints`, `limits`, `session_close`), and the emitter logs decision-chain output events at debug, the others at trace. `artha_api::stage_times` times the spans. Logging never changes output.
- Propose stage (WP-47): under `siddhi.outcome_entry_model = "conditional"` and `outcome_method = MonteCarlo` it builds the outcome's `EntryStage` from the plan (`ref_px`, entry order kind: market → `AtMarket`, limit → `Fall`, stop-limit → `Rise`, window `expiry − created`, day-type weights and per-type drift paths) and adds `outcome.low_entry_support` when the estimate fell back; an `Uncalibrated` probability that used the level correction adds `calibration.level_delta`, `calibration.level_weight`, `calibration.level_n`.
- Propose stage, row 1 (WP-46a): a candidate the screener rejected for a data reason (`NotWarm`, `StaleData`, `Halted`; `artha_strategy::data_rejection`) is recorded as an `Abstained` of every playbook eligible in the bucket, with no plan; before WP-46a only eligible candidates were evaluated and row 1 was never emitted.
- `SCAN_INTERVAL_MIN` (5). See [CODEMAP.md](../../CODEMAP.md) for the generated list.

Stages live one per module in `src/stages/` (table in `stages/mod.rs`). Within a minute close: broker →
ledger → position management → features → (on scan) screener → inference → strategies → allocation →
risk gate → order manager; evaluation runs on fills and at session close.

## Dependencies

`artha-core`, `siddhi-features`, `siddhi-models`, `siddhi-patterns`, `artha-market`, `artha-screener`, `artha-strategy`, `artha-portfolio`, `artha-risk`, `artha-exec`, `artha-eval` (dependency rule: `docs/02-architecture.md` §2); `serde_json`, `sha2`, `hex` for the output hasher; `tracing` for the stage spans and event lines. No `artha-store`, no async.

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap` iteration reaching an output, no I/O.
- The kernel takes `InputEvent`s only; truth stays in the drivers (a test checks no kernel module names it).
- Ledger and execution invariants (new-intent and fill rules) are checked after every step in debug builds; a failure halts the run and engages the kill switch. A stop may fill past its stop only in the bar that triggered it (docs/10 §3.6); the broker reports those stops (`PaperBroker::triggered_stops`) before the minute.
- An order created in a step can fill no earlier than the next bar (stage 1 runs before stage 7).
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.
- Every public item has a one-line doc comment.

## Readings of the spec

- Scans run every 5 completed regular minutes and at a bucket start; the interval is a constant, not config.
- Invalidation exits act one minute after the scan that saw the invalidation.
- The day-type prior starts from zero label counts; temperature cases are kept for `day_prior_sessions`.
- Every allocated plan is gated, including `qty = 0` (rejected with `ZeroQuantity`).
- Not implemented: the breakeven stop move (`breakeven_at_r`, off by default). `BucketEnd` exits are not
  used: positions may be held into later buckets (docs/08 §2 rule 2) and everything is flat by `flat_by`.
- Cold start (ADR 015): well-formed setups that fail the edge rule or the per-scan cap become shadow
  plans (`stages/shadow.rs`), resolved and fed to calibration but never sized, gated or ordered. A run first
  steps `burn_in_sessions` (default 5) learning-only sessions: `start_kernel` (drivers/backtest.rs) builds
  the kernel and steps them with outputs dropped, for both drivers; the kernel skips allocation, the gate and
  the ledger while `in_burn_in()`, refuses manual orders, and at the last burn-in close resets the trading
  statistics and queues `BurnInDone`, emitted first in the next step. Even so the default market has few
  setups (a 50-symbol, 3-session run of seed 7 has none), so the end-to-end test forces trend-up days and
  uses the `exercise` preset (`tests/common::exercise_config`); other trading tests keep `trading_config`
  (forced trend, `min_edge_r = −2`) and run without burn-in unless they test it (`common::with_burn_in`).
- `tests/additive.rs` pins the output of `shadow_enabled = false`, `burn_in_sessions = 0` to the code before
  shadow plans and burn-in (measured with the market model 2 change cherry-picked onto it). WP-44 re-pinned it
  twice, each step proved: the `r` of timeout resolutions is dropped (shadow timeout exit), and the pins were
  re-measured with the playbook offsets, which with the offsets switched off reproduce the previous pins.
- `tests/limits.rs` runs the kill and daily-loss scenarios under the `exercise` preset since WP-44: the playbook
  offsets widen young playbooks' intervals, so under Kelly sizing seed 7 first trades in session 5.
- `tests/null_market.rs` (ignored; `make null-market`): the null-market checks of docs/13 §5 rule 9 — check 1 on
  seeds 1–80 (power floor, C1–C3 within 3 seed-clustered SE), check 2 and the three-market table on seeds 1–10,
  × 60 × 200; seeds run on a thread pool; trades and cases valued at quote mids regenerated from the seed.

## How to test

```bash
cargo test -p artha-engine            # debug: invariants checked after every step (about 3 min)
cargo test -p artha-engine --release  # the same tests, fast
CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test --release -p artha-engine --test invariants -- --ignored --nocapture
                                      # A6: debug checks over 20 seeds x 20 sessions x 100 symbols, exercise preset
cargo bench -p artha-engine --bench kernel
cargo run --release -p artha-engine --example backtest_budget   # 200 x 60 and burn-in 5 x 200; wrap in /usr/bin/time -l
```
