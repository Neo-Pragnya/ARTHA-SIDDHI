# artha-engine

The kernel: wiring of the pipeline stages, scheduling by virtual time, run and backtest drivers.
Phase 1 runs on the synthetic market only; results are statements about the code and the generator.

## Public surface

- `Kernel::new(cfg, universe, warmup)` refuses `Environment::Live`; `step(&InputEvent, &mut Vec<OutputEvent>)`; `view() -> KernelView`.
- `KernelView`: read-only accessors (clock, bucket, features, inference, candidates, portfolio, orders, live plans, kill, trades, equity, resolutions, inference record, counts, summary).
- `run_backtest(&cfg) -> RunOutcome`, `run_backtest_with(&cfg, sink)`, `run_market(&cfg, market, sink)`, `market_for(&cfg)`. `RunOutcome` carries the output hash, the truth kept beside the kernel, and `into_seed_run()` for `artha-eval`.
- `PaperSession::new(&cfg)`, `advance(StepUnit::{Event, Minute, Scan, Bucket, Session}, &mut out)`, `run_to_end`, `queue_command` (applied at the next step boundary), `view`, `output_hash`, `take_truth`.
- `OutputHasher`, `hash_events`: SHA-256 over the JSON of each output event followed by `\n`.
- `SCAN_INTERVAL_MIN` (5). See [CODEMAP.md](../../CODEMAP.md) for the generated list.

Stages live one per module in `src/stages/` (table in `stages/mod.rs`). Within a minute close: broker →
ledger → position management → features → (on scan) screener → inference → strategies → allocation →
risk gate → order manager; evaluation runs on fills and at session close.

## Dependencies

`artha-core`, `siddhi-features`, `siddhi-models`, `siddhi-patterns`, `artha-market`, `artha-screener`, `artha-strategy`, `artha-portfolio`, `artha-risk`, `artha-exec`, `artha-eval` (dependency rule: `docs/02-architecture.md` §2); `serde_json`, `sha2`, `hex` for the output hasher. No `artha-store`, no async.

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap` iteration reaching an output, no I/O.
- The kernel takes `InputEvent`s only; truth stays in the drivers (a test checks no kernel module names it).
- Ledger and execution invariants (new-intent and fill rules) are checked after every step in debug builds; a failure halts the run and engages the kill switch.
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
- Cold start: with the default rules a fresh run proposes no plan (uncalibrated `p − 0.15` plus costs keep
  `exp_r_net_lo` below `min_edge_r`), and calibration learns only from proposed plans. The trading tests
  therefore force trend-up days and lower `min_edge_r` (`tests/common::trading_config`).

## How to test

```bash
cargo test -p artha-engine            # debug: invariants checked after every step (about 3 min)
cargo test -p artha-engine --release  # the same tests, fast
cargo bench -p artha-engine --bench kernel
cargo run --release -p artha-engine --example backtest_budget   # 200 x 60; wrap in /usr/bin/time -l
```
