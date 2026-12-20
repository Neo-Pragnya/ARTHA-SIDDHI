# WP-32 and WP-33 — follow-ups after the engine

Written 2026-12-19 after WP-30 reported and the console screens were integrated. Both packages change Rust only. WP-32 runs first; WP-33 starts from its branch. The console is adapted to both in WP-40.

---

## WP-32 — How calibration starts

### The defect

WP-30 found that with the default rules nothing trades: 0 plans in 3 sessions, 0 trades in 200 symbols × 60 sessions.

The cause is a loop in the specification, not in the code:

1. A plan exists only if it passes the edge rule ([08 §3](../08-strategies-and-plans.md), row 7).
2. With no resolved cases the probability is `Uncalibrated`, so its lower bound is `p − 0.15` ([07 §7.2](../07-siddhi-inference.md)), and `exp_r_net_lo` falls below `min_edge_r`.
3. Calibration learns only from resolved plans ([07 §7.1](../07-siddhi-inference.md)). There are none, so step 2 never changes.

The edge rule is right, and so is the penalty for an uncalibrated probability. What is wrong is that the calibration set is selected by the edge rule.

### Decision (ADR 015)

**Calibration learns from every well-formed setup, and a run starts with burn-in sessions that only learn.**

Two parts, both required.

#### Part 1 — Shadow plans

A setup that passes rows 1–6 of 08 §3 is *well formed*: it has an entry, a stop, a target, a sane stop distance and enough reward to risk. The kernel already estimates its outcome in order to apply row 7.

- If it then fails row 7 (edge) or row 8 (cap per scan), the kernel still emits the abstention as today, **and** keeps the plan as a *shadow plan*: `status = PlanStatus::Shadow`, `shadow_reason = Some(code)`.
- A shadow plan goes to the shadow tracker ([10 §6](../10-paper-execution.md)) and is resolved exactly like any other plan. Its `PlanResolution` enters the calibration set.
- A shadow plan is never ranked, sized, sent to the risk gate or turned into an order. It reserves no cash, no bucket budget and no slot. The portfolio and risk crates must not see it.
- 07 §7.1 becomes: "the calibration set at session *d* is every plan, real or shadow, that entered and was resolved before *d* opened."

Limits, so the set stays honest and bounded:

| Rule | Default | Field in `StrategiesConfig` |
|---|---|---|
| Shadow plans are kept | true | `shadow_enabled` |
| At most one tracked case per (strategy, symbol) at a time: no new shadow plan while a real or shadow plan from the same strategy is live on the symbol | — | — |
| A real plan takes the place of a live shadow plan from the same strategy and symbol **that has not entered**: the shadow plan gets `PlanStatus::Superseded` and is not resolved. One that has entered runs on to its resolution and does not block the real plan | — | — |
| After a shadow plan resolves, no new shadow plan for that (strategy, symbol) for | 30 min | `shadow_cooldown_min` |
| New shadow plans per scan, highest `p_raw` first, ties by input position | 12 | `max_shadow_per_scan` |
| Live shadow plans in total; above this no new ones are made | 400 | `max_live_shadow` |

A live shadow plan does **not** count in row 3 for real plans (no open position, no live real plan from this strategy).

Why this is statistically sound: isotonic regression estimates `E[outcome | p_raw]`. Selecting cases on a function of `p_raw` does not bias that estimate, but it removes the lower part of the range, so the map had no support where it was needed. Shadow plans give the map the whole range. The cool-down and the one-case rule keep near-duplicate cases from inflating `n`.

#### Part 2 — Burn-in sessions

`RunConfig` gains `burn_in_sessions: u32` (default 5, part of the config hash).

- The market provider generates `burn_in_sessions + sessions` trading sessions. `start_day` stays the first **reported** session; the burn-in sessions are the trading days before it; warm-up history ends before the first burn-in day.
- The kernel steps through burn-in sessions with the same `step` function. While in burn-in: every well-formed setup becomes a shadow plan with `shadow_reason = Some(AbstainCode::BurnIn)` (no cap by `max_shadow_per_scan`; `max_live_shadow` still applies), the allocator, risk gate and broker stages do nothing, the ledger is untouched and equity stays at `starting_cash`. Manual-order commands are refused with a clear error.
- Features, volatility forecasts, the regime filter, day-type posteriors, the retrospective labeller, shadow resolution and calibration run normally, so the first reported session opens with fitted maps.
- The drivers run burn-in at full speed before the first reported step: no pacing, outputs not broadcast and not stored. The output hash covers reported sessions only, plus one event emitted first in the reported stream:

```rust
pub struct BurnInSummary { pub sessions: u32, pub plans: u32, pub entered: u32, pub resolved: u32, pub by_strategy: Vec<StrategyCases> }
pub struct StrategyCases { pub strategy: StrategyRef, pub entered: u32, pub target: u32, pub stop: u32, pub timeout: u32 }
// OutputBody::BurnInDone(BurnInSummary)
```

- Sequence ids are not reset after burn-in.
- Evaluation excludes burn-in sessions from every trading statistic. The calibration report states how many of its cases came from burn-in and how many from shadow plans.
- Budget: burn-in of 5 sessions × 200 symbols ≤ 2 s in release. Backtests pay it once per seed.
- `burn_in_sessions = 0` is valid and gives the old behaviour plus Part 1.

Burn-in is not look-ahead: its sessions are strictly earlier than the reported ones. With real data (Phase 2) the same mechanism replays stored history before a paper session starts.

#### Part 3 — A preset for exercising the pipeline

Calibration may honestly conclude that a playbook has no edge on a given synthetic market; then it will not trade, which is the correct result but leaves orders, fills, the ledger and settlement unexercised.

Add a named preset `exercise`: `artha serve --preset exercise`, `artha backtest --preset exercise`, and `"preset": "exercise"` in `POST /runs`. It sets `strategies.min_edge_r = -1.0` and the two sizing settings of Part 4, and nothing else. The run label is prefixed `exercise: `. It is for testing the machinery; its results say nothing about a strategy, and every report of such a run must say so (reuse the mechanism of `SYNTHETIC_NOTICE`: a second notice `EXERCISE_NOTICE` in core, shown wherever the first is). The console marks such a run from `config.strategies.min_edge_r < 0`.

#### Part 4 — Size from the same distribution the edge rule uses (ADR 016)

Found by the wave 2 smoke run: plans with `exp_r_net_lo > 0` were sized to zero. The edge rule uses the simulated distribution of R (target, stop and timeout outcomes); the Kelly term of [09 §4.1](../09-portfolio-and-risk.md) used a two-outcome formula on `p_target.lo`, which ignores timeouts. The two must not disagree.

- `OutcomeEstimate` gains `r2_net_lo: f64`: the second moment `E[R_net²]` under the same conservative reweighting that gives `exp_r_net_lo` (the probability mass `p − lo` moved from the target outcome to the stop outcome, costs subtracted from every outcome). For the closed-form method it is computed from the three outcome probabilities and their R values.
- The risk fraction becomes the growth-optimal fraction to second order, `f* = exp_r_net_lo / r2_net_lo` (Kelly 1956; Thorp 2006: maximising `E[ln(1 + f·R)]` gives `f* ≈ μ/E[R²]` for small `f`). `f* ≤ 0` gives zero quantity; `f = min(risk_per_trade, kelly_fraction × f*)` as before. For a two-outcome bet this is slightly below the exact Kelly value, which is the safe side.
- Property test: `f* > 0` exactly when `exp_r_net_lo > 0`; `f*` is non-decreasing in `p_target.lo` with everything else fixed.
- `Policy` gains `kelly_enabled: bool` (default true). When false, `f = risk_per_trade` whatever the edge: fixed-fraction sizing. It exists for the `exercise` preset and for comparing sizing rules in the Lab.
- The `exercise` preset therefore sets three things: `strategies.min_edge_r = -1.0`, `policy.kelly_enabled = false`, `policy.risk_per_trade = 0.0025`.
- **`binding` when the quantity is zero** names the bound that reached zero, in the order Kelly (when `f* ≤ 0`), Risk, Cash, PositionCap, Liquidity, Bucket, Slots. `SizingBound::Zero` is kept only for `loss ≤ 0`; add `SizingBound::MinNotional` for the minimum-notional rule. The `zero_quantity` risk check carries the binding bound in its evidence, so a rejection reads "zero quantity: bucket envelope used up", not just "zero quantity".

#### Part 5 — Fills are on the tick

Found by the smoke run: a fill at 46.9863 while the ledger charged 46.99.

- The paper broker rounds every fill price to the tick **against the account** after spread and impact: a buy up, a sell down. A limit order still never fills worse than its limit (the limit is already on the tick). The shadow tracker uses the same rounding.
- The ledger, positions and trades use the fill price exactly as the fill states it. `Money::notional` must not round the price a second time; add a property test that `Σ ledger cash movements for a fill = qty × fill.px ± fees` to the micro-dollar.
- Update docs/10 §3 and §9.

#### Part 6 — Open items from the first integration

| Item | Decision |
|---|---|
| Average pairwise correlation in the Bull regime is 0.107; the target of docs/05 is 0.15–0.40 | Fix the generator, not the target: raise the market-factor share of variance in Bull until `make market-stats` passes for all regimes (aim near 0.20). Bump `MARKET_MODEL_VERSION`, regenerate the golden digest, and record the new table in docs/05 |
| `rv_m` (the 22-session term of the volatility forecast) needs 22 sessions of minute history; the market keeps 10 | Set `intraday_history_days` to 22 by default. Check that start-up of `artha serve` with 200 symbols stays under 2 s and say what it is |
| A full-session outcome simulation takes 7.9 ms against a 4 ms target | Accept. docs/07 §6 states the target as 4 ms for horizons up to 120 minutes and 8 ms for a full session; the scan budget of docs/02 is what binds, and it is met |

### Contract changes (record each in `docs/plan/contract-changes.md`)

- `PlanStatus` gains `Shadow`, `Superseded`.
- `TradePlan` gains `shadow_reason: Option<AbstainCode>` (`None` for real plans).
- `AbstainCode` gains `BurnIn`.
- `Abstention` gains `plan: Option<PlanId>` (the shadow plan made from it, if any).
- `StrategiesConfig` gains `shadow_enabled`, `shadow_cooldown_min`, `max_shadow_per_scan`, `max_live_shadow`.
- `OutcomeEstimate` gains `r2_net_lo`; `Policy` gains `kelly_enabled`; `SizingBound` gains `MinNotional`.
- `RunConfig` gains `burn_in_sessions`.
- `OutputBody` gains `BurnInDone(BurnInSummary)`; core gains `BurnInSummary`, `StrategyCases`, `EXERCISE_NOTICE`.
- API: `GET /plans` gains `shadow=only|exclude|include` (default `exclude`); plan items carry `shadow_reason`; `GET /runs/{id}` carries the burn-in summary; `POST /runs` and the CLI accept `burn_in_sessions` and `preset`.
- Store: shadow plans and their resolutions are stored like other plans (`plans.json` carries the status); a `burn_in` JSON column or row on the run.

Update docs/03, 04, 07 §7.1, 08 §3 and §6, 10 §6, 11 and the ADR index so the specification states the new rules as if they had always been there, and move this section's reasoning into ADR 015.

### Tests

1. Property: a shadow plan never produces an `AllocationDecision`, a `RiskDecision`, an order or a ledger entry, and never changes `PortfolioSnapshot`.
2. A run with `shadow_enabled = false`, `burn_in_sessions = 0` reproduces the pre-change output hash for the determinism seeds (the change is purely additive).
3. One tracked case per (strategy, symbol); supersession; cool-down; both caps.
4. Burn-in: equity equal to `starting_cash` at the first reported open; the first reported session's maps have `n > 0`; output hash identical on a double run; the shifted-future test still passes with burn-in on.
5. Truth isolation still holds: nothing in burn-in reads truth labels.
6. The existing end-to-end test no longer needs `min_edge_r = -2` or forced trend days if the default configuration now trades; if it still needs them, switch it to the `exercise` preset and say why in the report.

### Measurement (required, in `reports/wp-32.md`)

Run in release with the default configuration: `artha backtest --seeds 1..5 --sessions 60 --universe 200`. Report:

- shadow cases per session and per strategy; the session at which each strategy and the pooled map reach `Shrunk` and `Calibrated`;
- the reliability table of `p_raw` against the outcome over all entered cases (ten bins), Brier skill of `p_raw` and of the calibrated `p`;
- plans proposed, funded, trades, expectancy in R with its interval, and the share of sessions with at least one trade;
- the distribution of `exp_r_net` and `exp_r_net_lo` over well-formed setups (quantiles), per strategy;
- backtest time and peak memory against the budgets of docs/02.

**Do not tune any threshold to make trades appear.** If the default configuration still trades less than once per session on average, report the tables above and stop there; the architect decides what changes. If the reliability table shows that `p_raw` is far from the observed frequency in a way that points to a defect (for example a sign error in the drift path, or a horizon mismatch between the outcome model and the shadow tracker), find it, fix it and say what it was.

---

## WP-33 — What the console needs from the API

`reports/console-api-needs.md` in the workbench lists 15 needs found while building the screens. Decisions:

| # | Need | Decision |
|---|---|---|
| 1 | `ScreenerRow.top_pattern_p` as a full `Prob` | Yes: `top_pattern: Option<{ kind, prob: Prob }>` replaces the bare number |
| 2 | `?symbol=` on `GET /fills` and `GET /trades` | Yes |
| 3 | Calibration status for regime probabilities | No. They are a filtered model posterior and are labelled so. docs/04 says this explicitly |
| 4 | RV-pace history | Yes: `rv_pace` as a series in `/indicators` (`set=` value `rv_pace`), one value per minute: realised variance so far over the forecast for the same part of the session |
| 5 | Matching a manual order to its gate decision | Yes: the acknowledgement returns `client_ref` (server-generated); the plan, the `RiskDecision` and the order that follow carry the same `client_ref` |
| 6 | Allocation on `GET /plans` items | Yes: `qty: Option<i64>`, `binding: Option<SizingBound>` |
| 7 | Day filter on `/plans` and `/abstentions` | Yes: `?day=YYYY-MM-DD` |
| 8 | Pending settlements in `PortfolioSnapshot` | Yes: `pending_settlements: Vec<{ settle_day, amount }>`, ascending by day |
| 9 | Sign of `daily_loss` and `drawdown` in risk checks | Both are losses stated as positive fractions (of start-of-day equity, and of peak equity); limits are positive; a check passes when `value ≤ limit`. State it in docs/09 §5 and make the code agree |
| 10 | `seeds_done`, `seeds_total` on backtest list items | Yes |
| 11 | Headline result on `GET /runs` items | Yes: `net_pnl: Option<Money>`, `trades: Option<u32>`, from the latest session summary |
| 12 | Equity band across seeds in `BacktestReport` | Yes: `equity_band: Vec<{ day_index, p05, p50, p95 }>`, one point per session, as a fraction of starting cash |
| 13 | `rsi` series key in `/indicators` | Yes: the key is `rsi`; list the allowed `set=` values and their series keys in the OpenAPI document |
| 14 | `every=` on `/portfolio/history` | Yes, and add `every=day` (one point per session close) |
| 15 | Fixture WebSocket variants | Console only; no change |

Also add what WP-32 defined for the API if any of it is missing.

Regenerate `web/openapi.json` (or wherever WP-31 put the OpenAPI output), update docs/04 and `docs/plan/contract-changes.md`, add a test per item, and keep `make check` and `make determinism` green.
