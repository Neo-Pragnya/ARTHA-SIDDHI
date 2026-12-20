# siddhi-features

Streaming indicators, bar aggregation and feature assembly (docs/06 §1–5). Pure.

## Public surface

- `Indicator` (`update` → `None` until warm, `warmup`, `reset`) and `batch` (folds the stream; no second formula).
- Indicators: `Sma`, `Ema`, `Wilder`, `RollingStd`, `RollingMinMax`, `RollingMedian`, `ZScore`, `RobustZ`,
  `TrueRange`, `Atr`, `Rsi`, `Macd`, `Adx`, `Bollinger`, `Keltner`, `Squeeze`, `Donchian`, `HvCloseClose`,
  `HvParkinson`, `HvGarmanKlass`, `HvRogersSatchell`, `HvYangZhang`, `EwmaVar`, `RealizedVar`, `SessionVwap`,
  `RvolTod`, `EfficiencyRatio`, `Pivots`, `OpeningRange`; `Aggregator` (1m → 5m, 15m, 1d).
- `ring::{Ring, MonoDeque, Window}`: fixed buffers allocated once.
- `SymbolState`: `new(info, cfg)`, `warm_up(daily, minute_sessions, benchmark_daily)` (since WP-44 the same as
  `warm_up_session` for each minute session, then `warm_up_daily(daily, benchmark_daily)`; the streamed warm-up
  calls the two halves; a test shows the order does not change any feature), `on_session_open(day)`,
  `set_vol_context(sigma_day, cum_share)`, `set_halted(bool)`, `on_minute(bar, quote, min_of_session)`,
  `on_session_close(day, benchmark_ret)`, `features()`, `bars(tf)`, `indicator_series(tf, set)`.
- `FeatureConfig` (retention, opening range, rvol days, pivot strength, EWMA λ), `IndicatorSet`, `IndicatorSeries`.

## Engine call order (per trading day)

`on_session_open(day)` → `set_vol_context(σ_day, U)` (σ_day: forecast session std, fraction; `U[t]`:
cumulative seasonal variance share through minute `t`) → `on_minute` for every one-minute bar (pre, regular,
post) → benchmark first: `on_session_close(day, None)`, then every other symbol with
`bench.features().daily.ret_1d`. `rv_pace` is `None` until `set_vol_context` is called that day.

## Invariants

- Completed bars only: 5- and 15-minute values change only when their bucket completes; daily features are
  as of the previous close during a session.
- Baselines that normalise the current value exclude it (`ZScore`, `RobustZ`, `rvol_tod`).
- Invalid bars are not fed and count in `quality.bars_missing_today`; zero-volume bars are flat for price
  indicators and add nothing to volume ones. Gaps in minutes count as missing.
- No allocation in `on_minute` after warm-up: rings, profiles and retention buffers are sized at construction.
- Deterministic: no wall clock, no randomness, no hash-map iteration, no I/O.
- Retention: 1m and 5m bars for `intraday_history_days` sessions, 15m for 20, daily for all.

## Testing

```bash
cargo test -p siddhi-features              # golden values, naive references, property tests, state tests
PROPTEST_CASES=2000 cargo test -p siddhi-features --release prop_
cargo bench -p siddhi-features --bench minute_close   # minute_close_200_symbols, target < 150 µs
```

Naive reference implementations (closed-form exponential averages, two-pass windows) live in `src/naive.rs`
(test-only); every indicator is compared at 1e-9 relative on seeded and proptest-generated bars, including
constant price, zero volume, zero range and gaps.
