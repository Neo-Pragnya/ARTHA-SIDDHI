# 11 — Evaluation and backtest

`artha-eval` turns the record of a run into measurements: what happened, to which decision it is attributed, how good the stated probabilities were, and how far the numbers can be trusted. It is pure and works the same on a live paper run and on a finished backtest.

Every figure is reported with its sample size. A ratio on fewer than 30 trades is not reported (`None`).

## 1. Principles

1. **Net, always.** Results are after spread, impact and fees. Gross figures appear only beside the net ones.
2. **In R as well as in money.** R (result ÷ planned risk) makes strategies with different stops comparable.
3. **Intervals, not points.** Expectancy and Sharpe come with a resampling interval.
4. **Count the trials.** The more configurations were tried, the less a good result means; the deflated Sharpe accounts for it.
5. **Synthetic is labelled.** Every report carries `synthetic: true` and the generator version.

## 2. A trade

A `Trade` ([03 §7](03-contracts.md)) is produced when a position returns to zero. With entry fills `(q_i, p_i)`, exit fills `(q_j, p_j)`, fees `F`, planned risk per share `R₁ = plan.r_per_share` and quantity `Q`:

```
entry_px = Σ q_i p_i / Q          exit_px = Σ q_j p_j / Q
gross = Σ q_j p_j − Σ q_i p_i     net = gross − F
r     = net / (Q × R₁)            (a manual trade without a plan uses entry − stop; None if no stop)
mfe_r = (mfe_px − entry_px)/R₁    mae_r = (entry_px − mae_px)/R₁
slip_entry_bps, slip_exit_bps: quantity-weighted fill slippage
hit_target = exit_reason is Target
```

## 3. Run metrics

From the trades `1..n` and the daily equity series `E_0..E_D` (session closes; `E_0` the starting cash), with daily returns `ρ_d = E_d/E_{d−1} − 1`:

| Metric | Definition |
|---|---|
| Net result | `Σ net`; also as `E_D/E_0 − 1` |
| Trades, win rate | `n`; share with `net > 0` |
| Expectancy | `mean(r)` — with interval (§4.1) |
| Average win, average loss, payoff ratio | Means of positive and negative `r`; their ratio |
| Profit factor | `Σ net⁺ / |Σ net⁻|` |
| Maximum drawdown | `max_d (1 − E_d / max_{s≤d} E_s)`; also the intraday figure from the 5-minute portfolio series |
| Sharpe | `mean(ρ)/std(ρ) × √252`, sample standard deviation; reported with "daily returns, D sessions, risk-free rate 0" |
| Sortino | `mean(ρ)/√mean(min(ρ,0)²) × √252` |
| Tail loss | Mean of the worst 5% of `r` (expected shortfall in R) |
| Exposure | Mean gross exposure ÷ equity over session minutes; turnover = `Σ buy notional / mean equity` |
| Fill quality | Fill rate of entries (filled ÷ submitted quantity); mean entry and exit slippage in bps; cost share = `Σ(spread + impact + fees) / Σ |gross|` |
| Holding time | Median `hold_min` |
| Plans | Proposed (real plans only; shadow plans are not counted), funded, entered, abstentions by code, rejections by risk code |
| Target accuracy | Share of entered plans (shadow resolution) that reached target, against mean stated `p_target` |

Every metric covers the reported sessions only: burn-in sessions (§8) contribute no trade, equity point, count, abstention or inference-record session. Target accuracy uses real plans; shadow plans are scored by the calibration report.

`GroupStats` computes the same set over a subset; `groups(by)` splits by strategy, bucket, regime at entry, thesis, exit reason, or session.

## 4. How far to trust it

### 4.1 Interval for expectancy

Trades within a session share a market, so trades are not independent. Resample **sessions**: a stationary bootstrap (Politis and Romano 1994) over the sequence of sessions with mean block length 5, `B = 2,000` replications, seeded by the run. Each replication recomputes `mean(r)` over the trades of the drawn sessions. Report the 5th and 95th percentiles. With fewer than 10 sessions the interval is `None`.

### 4.2 Probabilistic Sharpe ratio

The probability that the true Sharpe exceeds a benchmark `SR*`, allowing for skewness `γ₃` and kurtosis `γ₄` of the daily returns (Bailey and López de Prado 2012), with `ŜR` the non-annualised Sharpe and `D` sessions:

```
PSR(SR*) = Φ( (ŜR − SR*)·√(D − 1) / √(1 − γ₃·ŜR + ((γ₄ − 1)/4)·ŜR²) )
```

Reported for `SR* = 0`.

### 4.3 Deflated Sharpe ratio

When `N` configurations have been tried, the best of them looks good by chance. The expected maximum Sharpe under the null (Bailey and López de Prado 2014), with `V` the variance of the Sharpe ratios across the trials and `γ ≈ 0.5772` the Euler–Mascheroni constant:

```
SR₀ = √V · ( (1 − γ)·Φ⁻¹(1 − 1/N) + γ·Φ⁻¹(1 − 1/(N·e)) )
DSR = PSR(SR₀)
```

`N` is the number of distinct `config_hash` values with a stored backtest report under the same label family; `V` is computed from their Sharpe ratios. With `N = 1`, `DSR = PSR(0)`. The report prints `N`.

### 4.4 Across seeds

A backtest over `S` seeds reports, for each headline metric, the median and the 5th–95th percentile across seeds, the share of seeds with a positive net result, and the pooled figures over all trades. Seeds are independent markets, so this spread is the honest picture of what the configuration does on this generator.

## 5. Truth report (synthetic runs only)

Scores inference against the generator's hidden labels. Computed after a session has closed, never during it.

| Section | Content |
|---|---|
| Regime | Accuracy of the arg-max label at each close; multi-class log loss; both against two baselines — uniform, and "same as the fitted state yesterday"; mean delay in sessions between a true regime change and the arg-max following it |
| Retrospective labeller | Confusion matrix of the end-of-day label against the true day type; accuracy |
| Day-type posterior | At 10:00, 11:00, 13:00 and 15:00: log loss and top-1 accuracy against the true day type, against the uniform baseline and the class-frequency baseline; the earliest of those times at which the true type's probability exceeded 0.5, as a distribution |
| Episodes | Top-1 accuracy and log loss of the episode scores against the true episode, against the class-frequency baseline |
| Volatility | Correlation and mean ratio of forecast `sigma_day` to the true `σ_i,d`; mean absolute percentage error |
| Plans by true day type | For each strategy: plans, entered, target rate and mean R, split by the true day type — shows whether a playbook fires on the days it is meant for |

## 6. Types (in `artha-core::eval`)

```rust
pub struct Interval { pub lo: f64, pub hi: f64 }
pub struct GroupStats {
    pub key: String,                         // "all", or the group's value
    pub trades: u32, pub wins: u32,
    pub net: Money, pub gross: Money, pub fees: Money,
    pub win_rate: Option<f64>, pub expectancy_r: Option<f64>, pub expectancy_ci: Option<Interval>,
    pub avg_win_r: Option<f64>, pub avg_loss_r: Option<f64>, pub payoff: Option<f64>, pub profit_factor: Option<f64>,
    pub tail_r: Option<f64>, pub median_hold_min: Option<f64>,
    pub slip_entry_bps: Option<f64>, pub slip_exit_bps: Option<f64>,
    pub target_rate: Option<f64>, pub mean_p_target: Option<f64>,
}
pub struct EvalSummary {
    pub as_of: Ts, pub synthetic: bool, pub sessions: u32,
    pub start_equity: Money, pub equity: Money, pub net_return: f64,
    pub overall: GroupStats,
    pub max_drawdown: f64, pub max_drawdown_intraday: f64,
    pub sharpe: Option<f64>, pub sortino: Option<f64>, pub psr: Option<f64>, pub sharpe_note: String,
    pub exposure: f64, pub turnover: f64, pub fill_rate: Option<f64>, pub cost_share: Option<f64>,
    pub plans_proposed: u32, pub plans_funded: u32, pub plans_entered: u32,
    pub abstentions: Vec<(AbstainCode, u32)>, pub rejections: Vec<(RiskCode, u32)>,
}
pub struct ReliabilityBin { pub lo: f64, pub hi: f64, pub n: u32, pub mean_stated: f64, pub observed: f64, pub ci: Interval }
pub struct CalibrationReport {
    pub n: u32, pub base_rate: f64,
    pub brier: f64, pub brier_baseline: f64, pub brier_skill: f64,
    pub log_loss: f64, pub log_loss_baseline: f64, pub ece: f64,
    pub bins: Vec<ReliabilityBin>,
    pub by_strategy: Vec<StrategyBrier>,               // id, n, brier, brier_baseline, offset_delta, offset_weight
    pub status_counts: Vec<(CalibrationStatus, u32)>,
    pub from_shadow: u32,                              // cases from shadow plans of the reported sessions
    pub from_burn_in: u32,                             // cases from burn-in shadow plans; the rest are real plans
}
pub struct Confusion { pub labels: Vec<PatternKind>, pub counts: Vec<Vec<u32>> }      // rows = truth
pub struct TimedScore { pub at: String, pub n: u32, pub log_loss: f64, pub log_loss_uniform: f64, pub log_loss_freq: f64, pub top1: f64, pub top1_climatology: f64 }
pub struct TruthReport {
    pub sessions: u32,
    pub regime_accuracy: f64, pub regime_log_loss: f64, pub regime_log_loss_uniform: f64, pub regime_persistence_accuracy: f64, pub regime_mean_delay: Option<f64>,
    // WP-47, all #[serde(default)]: the climatology reference (constant forecast = the run's truth frequencies) and Brier
    pub regime_log_loss_climatology: f64, pub regime_accuracy_climatology: f64,
    pub regime_brier: f64, pub regime_brier_uniform: f64, pub regime_brier_climatology: f64,
    pub labeller: Confusion, pub labeller_accuracy: f64,
    pub day_type: Vec<TimedScore>,
    pub episode_top1: f64, pub episode_log_loss: f64, pub episode_log_loss_freq: f64,
    pub vol_corr: f64, pub vol_ratio: f64, pub vol_mape: f64,
    pub plans_by_true_day_type: Vec<(String, PatternKind, u32, u32, Option<f64>, Option<f64>)>,   // strategy, true type, plans, entered, target rate, mean R
}
pub struct SeedResult { pub seed: u64, pub run_id: RunId, pub summary: EvalSummary, pub output_hash: String }
pub struct Spread { pub median: f64, pub p05: f64, pub p95: f64 }
pub struct BacktestReport {
    pub report_id: String, pub label: Option<String>, pub config_hash: String,
    pub synthetic: bool, pub market_model_version: u32,
    pub status: String,                      // "running" | "completed" | "failed"
    pub seeds: Vec<SeedResult>,
    pub net_return: Spread, pub expectancy_r: Spread, pub sharpe: Spread, pub max_drawdown: Spread,
    pub positive_share: f64,
    pub pooled: EvalSummary, pub groups: Vec<(String, Vec<GroupStats>)>,
    pub calibration: CalibrationReport, pub truth: TruthReport,
    pub trials: u32, pub dsr: Option<f64>,
    pub notice: String,                      // SYNTHETIC_NOTICE, then NULL_MARKET_NOTICE on the null market, then EXERCISE_NOTICE for an exercise run
    pub equity_band: Vec<EquityBandPoint>,   // one point per reported session (WP-33)
}
pub struct EquityBandPoint { pub day_index: u32, pub p05: f64, pub p50: f64, pub p95: f64 }
pub struct StrategyBrier { pub id: String, pub n: u32, pub brier: f64, pub brier_baseline: f64,
                           pub offset_delta: f64, pub offset_weight: f64 }   // end-of-run playbook offset, 07 §7.2 (WP-44)
```

`equity_band[i]` is computed by `artha_eval::equity_band`: for reported session `i` (0 = the first), the 5th, 50th and 95th percentiles (linear interpolation between order statistics, as for `Spread`) of `E_{i+1} / E_0` over the seeds that have session `i`, where `E_{i+1}` is the seed's session-close equity and `E_0` its starting equity. Seeds with a non-positive starting equity are left out; a backtest with no seeds has an empty band. It is the across-seed spread of the equity curve, for the console's median line and 5–95 % band; on a synthetic market it says nothing about real returns.

Tuples in these types serialise as arrays; the builder may replace any tuple with a named struct of the same fields if the OpenAPI output reads better — record it in the contract-changes file.

## 7. Public surface

```rust
pub fn summarize(trades: &[Trade], equity_daily: &[(TradingDay, Money)], equity_intraday: &[(Ts, Money)], counts: &RunCounts, seed: u64) -> EvalSummary;
pub fn groups(trades: &[Trade], by: GroupBy, sessions: &[TradingDay], seed: u64) -> Vec<GroupStats>;
pub fn calibration(resolutions: &[(TradePlan, PlanResolution)]) -> CalibrationReport;
pub fn truth_report(truth: &[TruthSession], record: &InferenceRecord) -> TruthReport;
pub fn stationary_bootstrap_ci(per_session: &[Vec<f64>], mean_block: f64, reps: u32, seed: u64) -> Option<Interval>;
pub fn psr(returns: &[f64], sr_star: f64) -> Option<f64>;
pub fn deflated_sharpe(returns: &[f64], trial_sharpes: &[f64]) -> Option<f64>;
pub fn aggregate(seeds: Vec<SeedRun>, meta: &BacktestMeta) -> BacktestReport;
pub fn day_type_first_confident(truth: &[TruthSession], record: &InferenceRecord) -> FirstConfident;
```

How `artha-eval` reads this page (see its README for the full surface):

- `RunCounts`, `ShadowTally`, `GroupBy`, `InferenceRecord` (with `SessionInference`, `SymbolInference`, `DayTypeSnapshot`, `Checkpoint`, `PlanOutcome`), `SeedRun` and `BacktestMeta` are defined in `artha-eval`, not in core. `RunCounts` carries `as_of`, `E_0` (`start_equity`), plan counts, abstentions, rejections, entry quantities, spread and impact cost, buy notional, gross exposure samples and the shadow tally; `equity_daily` holds the closes `E_1..E_D`.
- A `SeedResult` alone cannot be pooled, so `aggregate` takes each seed's trades, equity, resolutions, truth and record (`SeedRun`). It sorts seeds first. The pooled summary treats the seeds' sessions as one sequence; equity and counts are summed, drawdowns are the worst seed, exposure, turnover, fill rate and cost share are the mean over seeds. `trials = other_trial_sharpes.len() + 1`; trial Sharpe ratios are de-annualised before the DSR. A `Spread` with no defined value is zeros.
- Minimum samples: all ratios, including Sharpe, Sortino, PSR and DSR, need 30 trades; the expectancy interval also needs 10 sessions; the Sharpe family also needs 10 daily returns. PSR uses the sample standard deviation for `ŜR` and population moments for `γ₃`, `γ₄`. Profit factor and payoff are `None` without a loss; tail loss averages the worst `ceil(5% · n)` results.
- Trades belong to the session of their exit. Target rate and mean `p_target` come from the shadow tally when it is non-empty, otherwise from the trades.
- Calibration scores entered plans only, lists non-empty reliability bins, and all three statuses. The truth report uses in-sample class frequencies for the frequency baseline (the climatology reference: `log_loss_freq` and `top1_climatology` for day types, `regime_*_climatology` for the regime; a reference line the model never sees), and counts a regime delay only when the arg-max reaches the new state before the next true change. The distribution of the first confident checkpoint is returned by `day_type_first_confident` until `TruthReport` has a field for it.

## 8. Backtest

`artha backtest --seeds 1..20 --sessions 20 [--universe 200] [--label L] [--start-day D] [--burn-in-sessions N] [--preset exercise] [--market-preset standard|hard|null] [--workers N] [--json]`

Before it starts, the command prints to standard error the memory it expects: `artha: expected peak memory about M MB (W worker(s) x P MB for S symbols)`, with `P = artha_engine::expected_worker_memory_mb(S) = 60 + 0.8·S` (integer arithmetic: `60 + S·4/5`). The warm-up is streamed (WP-44): each warm-up session's minute bars go to the models and are dropped before the next session is generated, so a worker holds one session of minute bars, not 22. Measured on the development machine, one worker of 200 symbols × 60 sessions peaks at about 195 MB footprint (279 MB resident); the 400 MB budget of [02 §10](02-architecture.md) is per worker.

**Market presets (WP-44).** `--market-preset` (`"market_preset"` in `POST /runs` and `POST /backtests`; `artha serve --market-preset`) sets `market.drift_scale` ([05 §4.1](05-mock-market.md)): `standard` 1, `hard` 0.35 (`HARD_DRIFT_SCALE`), `null` 0. The preset is applied before the request's `market` overrides, which win. A run with `drift_scale = 0` is a null-market run (`RunConfig::is_null_market`): its label is prefixed `null market: ` (before any `exercise: ` prefix, so `null market: exercise: …`), every report and `/meta` notice carries `NULL_MARKET_NOTICE` after `SYNTHETIC_NOTICE` (`artha_core::eval::notice_for(exercise, null_market)`), the aggregation input `artha_eval::BacktestMeta.null_market` is true when any seed's configuration is a null-market one, and the console shows a `NULL` mark. On the null market no rule has an edge; `make null-market` is the check of [13 §5](13-testing-and-gates.md) rule 9.

**Burn-in.** Every run, paper or backtest, starts with `burn_in_sessions` sessions (default 20 since WP-47, part of the config hash) on the trading days before `start_day`; warm-up history ends before the first of them. The kernel steps them with the same `step`: features, volatility, the regime filter, day-type posteriors, the labeller, shadow resolution and calibration run normally, while every well-formed setup becomes a shadow plan with `shadow_reason = BurnIn` ([08 §3.1](08-strategies-and-plans.md)); allocation, the risk gate and the broker do nothing, the ledger is untouched (the opening deposit is booked at the first reported open), equity stays at `starting_cash`, and manual orders are refused with `command_refused`. The drivers step burn-in at full speed before the first reported step: its outputs are not hashed, stored or broadcast, and its truth is not kept. At the first reported step the kernel emits, first, `BurnInDone(BurnInSummary)`; trading statistics restart there (calibration cases and resolutions are kept), and sequence ids continue. The first reported session therefore opens with fitted calibration maps. `burn_in_sessions = 0` gives a cold start. Burn-in is not look-ahead: its sessions are strictly earlier than the reported ones. Budget: 20 sessions × 200 symbols ≤ 4 s in release (measured 1.75 s, WP-47); a backtest pays it once per seed. The default was 5 until WP-47; with 5 most seeds reached the first reported session with fewer than 20 pooled cases, so the platform stated the raw probability. The calibration report states how many of its cases came from burn-in (`from_burn_in`) and from shadow plans of the reported sessions (`from_shadow`).

```rust
pub struct BurnInSummary { pub sessions: u32, pub plans: u32, pub entered: u32, pub resolved: u32, pub by_strategy: Vec<StrategyCases> }
pub struct StrategyCases { pub strategy: StrategyRef, pub entered: u32, pub target: u32, pub stop: u32, pub timeout: u32 }
```

**Exercise preset.** Calibration may honestly conclude that no playbook has an edge on a given synthetic market; then nothing trades, which is correct but leaves orders, fills, the ledger and settlement unexercised. The preset `exercise` (`artha serve --preset exercise`, `artha backtest --preset exercise`, `"preset": "exercise"` in `POST /runs` and `POST /backtests`) sets `strategies.min_edge_r = −1`, `policy.kelly_enabled = false` and `policy.risk_per_trade = 0.0025`, and nothing else, and prefixes the label with `exercise: `. A run with `min_edge_r < 0` is an exercise run (`RunConfig::is_exercise`): every report of it carries `EXERCISE_NOTICE` after `SYNTHETIC_NOTICE`, and the console marks it. Its results say nothing about a strategy.

1. Resolve the configuration; compute `config_hash`; create the report row with status `running`.
2. For each seed, on a worker thread: build the synthetic market, warm up, run the kernel unpaced for the requested sessions, collect trades, equity, resolutions, the inference record and truth; compute the per-seed summary and the output hash.
3. Aggregate into a `BacktestReport`; count trials for the deflated Sharpe; store the report and the per-seed runs.
4. Print a short table: per seed (net return, trades, expectancy, drawdown) and the cross-seed spread.

Walk-forward is inherent: within a run every model and calibration map used on session *d* was fitted on sessions before *d* ([07 §1](07-siddhi-inference.md)). Development seeds are 1–100; held-out seeds 1001–1100 are for reports only ([13 §5](13-testing-and-gates.md)); the command warns when a held-out seed is used with a label that has been run before under a different configuration.

## 9. Tests

- Hand-computed cases for every metric in §3, including the empty set, one trade, all wins, all losses.
- `psr` and `deflated_sharpe` against values computed independently; `DSR ≤ PSR(0)` when `N > 1`.
- The bootstrap is deterministic for a seed and its interval contains the sample mean.
- Calibration scores: a perfectly calibrated synthetic set gives a Brier skill near the theoretical value and an ECE near 0; a constant forecast at the base rate gives skill 0.
- The truth report on a run where inference is replaced by the truth gives accuracy 1 and on uniform inference matches the uniform baseline.
- Aggregation is independent of the order of seeds.
- Each strategy's calibration row carries its end-of-run offset; a hand example gives `δ = ±0.25`, `w = 4/54` (WP-44).
- Null market (`make null-market`, slow, not in `make check`): the checks of [13 §5](13-testing-and-gates.md) rule 9.
- Burn-in: equity equals `starting_cash` at the first reported open and the deposit is in the reported stream; plans of the first reported session use maps with `n > 0`; burn-in emits no allocation, risk decision, order, fill, ledger entry or trade; the output hash is identical on a double run and between paper and backtest; the shifted-future and truth-isolation tests pass with burn-in on.

## References

- Bailey, D. and López de Prado, M. (2012). The Sharpe ratio efficient frontier. *Journal of Risk* 15.
- Bailey, D. and López de Prado, M. (2014). The deflated Sharpe ratio: correcting for selection bias, backtest overfitting and non-normality. *Journal of Portfolio Management* 40.
- Harvey, C., Liu, Y. and Zhu, H. (2016). …and the cross-section of expected returns. *Review of Financial Studies* 29.
- Politis, D. and Romano, J. (1994). The stationary bootstrap. *Journal of the American Statistical Association* 89.
- White, H. (2000). A reality check for data snooping. *Econometrica* 68.
