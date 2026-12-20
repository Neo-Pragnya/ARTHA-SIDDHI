# artha-eval

Trade and run metrics, attribution, calibration and truth reports (docs/11). Pure: the same functions
score a live paper run and a finished backtest. Results are on a synthetic market and say so.

## Public surface

| Item | What it does |
|---|---|
| `summarize(trades, equity_daily, equity_intraday, &RunCounts, seed)` | `EvalSummary` of docs/11 §3; `equity_daily` holds the closes `E_1..E_D`, `E_0` is `RunCounts::start_equity` |
| `groups(trades, GroupBy, sessions, seed)` | `GroupStats` per strategy, bucket, regime, thesis, exit reason or session, ordered by key |
| `calibration(&[(TradePlan, PlanResolution)])` | Brier, log loss, reliability bins, ECE, per strategy (with the end-of-run playbook offset `offset_delta`, `offset_weight` against a local isotonic fit on `p_raw`, WP-44) and status counts of entered plans |
| `truth_report(&[TruthSession], &InferenceRecord)` | Inference against the generator's labels (docs/11 §5); since WP-47 also the regime Brier score and the climatology reference (constant forecast = the run's truth frequencies) for regime accuracy, log loss and Brier and for day-type top-1 |
| `day_type_first_confident(..)` | Earliest checkpoint where the true day type exceeded 0.5 (not yet a `TruthReport` field) |
| `stationary_bootstrap_ci(per_session, mean_block, reps, seed)` | 90% interval of the mean, resampling sessions |
| `sharpe`, `sharpe_daily`, `sortino`, `psr`, `deflated_sharpe`, `expected_max_sharpe` | Sharpe family of daily returns |
| `aggregate(Vec<SeedRun>, &BacktestMeta)` | `BacktestReport`: cross-seed spreads, pooled summary, groups, calibration, truth, DSR, `equity_band`; `expectancy_r` and `sharpe` are `None` when no seed has a value, else spread over the seeds that do |
| `compare(report_a, a, report_b, b, paired)` | `Comparison` of two reports seed by seed (WP-46a, docs/11 §8.1): per-seed differences of `net_return`, `expectancy_r`, `max_drawdown`, `trades`, their mean and a 90 % bootstrap interval over seeds (`COMPARE_RESAMPLES = 2000`, `COMPARE_SEED = 46`); unpaired resamples each report independently |
| `equity_band(&[SeedRun])` | Per reported session: p05/p50/p95 across seeds of session-close equity ÷ starting equity |
| `RunCounts`, `ShadowTally`, `GroupBy` | Inputs of `summarize` / `groups` |
| `InferenceRecord`, `SessionInference`, `SymbolInference`, `DayTypeSnapshot`, `Checkpoint`, `PlanOutcome` | What inference said per session, for the truth report |
| `max_drawdown`, `daily_returns`, `session_of` | Helpers the engine can reuse |

## Minimum samples

Ratios (win rate, expectancy, averages, payoff, profit factor, tail loss, target rate, Sharpe,
Sortino, PSR, DSR) are `None` below `MIN_TRADES = 30` trades. The expectancy interval also needs
`MIN_SESSIONS = 10` sessions; Sharpe-type ratios need `MIN_RETURNS = 10` daily returns. Totals, median
hold time, slippage and mean stated `p_target` are reported from one trade.

## For the engine

- Keep a `RunCounts` (plan counts, abstentions, rejections, entry quantities, spread and impact cost,
  buy notional, gross exposure at the 5-minute equity timestamps, `ShadowTally`).
- After each session close push one `SessionInference` (regime at the close, per symbol the day-type
  snapshots at 10:00/11:00/13:00/15:00 via `DayTypeSnapshot::from_posterior`, `episode_probs`, the
  `sigma_day` forecast made at the open, the retrospective label) and a `PlanOutcome::new` per resolved plan.
- A backtest builds one `SeedRun` per seed; `BacktestMeta::other_trial_sharpes` are the annualised
  `pooled.sharpe` of the other stored configurations of the label family.
- Trades are attributed to the session of their exit (`session_of`, America/New_York date).

## Dependencies

`artha-core`, `serde`, `serde_json` (wire names of group keys), `statrs` (normal CDF and inverse),
`rand` + `rand_chacha` (seeded bootstrap).

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap` (only `BTreeMap`), no I/O.
- `aggregate` sorts seeds first, so its result does not depend on their order.
- Every log loss clips probabilities to `[1e-6, 1 − 1e-6]`.

## Testing

`cargo test -p artha-eval`: hand-computed metric cases (`tests/metrics.rs`), PSR/DSR against values
computed independently, calibration (`tests/calibration.rs`), truth (`tests/truth.rs`), aggregation
(`tests/aggregate.rs`) and property tests (`tests/properties.rs`).
