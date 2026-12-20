# Cases: abstentions

A playbook that sees no trade does not stay silent. It records an **abstention** with a code and the evidence for it, so "nothing happened" can always be explained. The codes and the order they are checked in are the common rules of [08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal):

1. **Data first** (row 1). A candidate the screener rejected for a data reason is an abstention of every playbook of the bucket: `not_warm` (too little minute history for the features), `stale_data` (the first bar after a gap in the feed) or `halted`. The evidence is `candidate.eligible`, with the screener's rejection in its note.
2. **Regime** (row 2). `regime_blocked` when P(Stress) is at or above `stress_block` (0.5) and the regime filter is warm.
3. **Setup** (rows 5 and 6, and each playbook's own conditions in [08 §4](../08-strategies-and-plans.md#4-playbooks)). `no_setup` carries every forming and setup condition with its value, its threshold and pass or fail, so the condition that failed is named.
4. **Edge** (row 7). The outcome estimate's lower expected net R must reach `min_edge_r`. The result is `costs_exceed_edge` when the gross edge would pass and costs take it below, and `negative_edge` when even the gross edge fails.
5. **Cap per scan** (row 8). Beyond `max_plans_per_scan`, the rest of a scan's setups are `low_confidence`, the weakest first.
6. **Burn-in** ([08 §3.1](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in)). During burn-in every well-formed setup is a shadow plan with `burn_in`, and there are no real plans.

`outside_bucket` exists in the enum but nothing emits it. A playbook outside its bucket is simply not asked, and `abstain.outside_bucket` shows that silence.

Most cases here follow a natural session found by a scan over development seeds 1–40. Their abstentions have no scripted price behind them; the evidence in the expectation table is the record.

**Try it yourself** (each edit was run when this page was written):

- `abstain.regime_blocked` with `strategies.stress_block = 0.99`: the same scans abstain with `no_setup` instead of `regime_blocked`. Once the regime rule lets the scan through, the setup conditions decide.
- Any case with `--dump abstention --symbol <n>` lists every abstention of the run on that symbol with its full evidence.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:abstain.burn_in begin -->
### `abstain.burn_in`

**BurnIn: during the burn-in sessions every well-formed setup becomes a shadow plan**

**Shows:** [docs/08-strategies-and-plans.md#31-shadow-plans-and-burn-in](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) · **Level:** run · **Case file:** `cases/abstain/burn_in.toml`

**Setup:** A natural run: seed 3, a 20-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). One burn-in session before the reported session.

```bash
artha case run abstain.burn_in    # the expectations, pass or fail, and the output hash
artha case run abstain.burn_in --dump burn_in    # the rows behind them, as JSON lines
artha case run abstain.burn_in --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0001 (>= 0.35: fail); day_type.p_spike_fade = 0.9999 (<= 0.35: fail); 8 times, the last at day 0 10:25
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 8 — failed: day_type.p_trend_up = 0.281 (>= 0.35: fail); 3 times, the last at day 0 10:15
- day 0 10:15 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.2785 (>= 0.35: fail); 2 times, the last at day 0 10:20
- day 0 10:20 — plan 3 `orb_long` (real): entry stop_limit 260.21, stop 258.57, target 260.61, R/share 0.68, P(target) 0.3983 (uncalibrated), E[R net, lo] -0.5909; final status expired
- day 0 10:20 — sizing of plan 3: qty 38 = the smallest of risk 301, cash 383, position cap 38, liquidity 69738, bucket 87 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 1 (entry) buy stop_limit (stop 259.25, limit 259.32) × 38: new → expired (plan expiry)
- day 0 10:20 — order 2 (stop_loss) sell stop at 258.57 × 38: held → cancelled (parent expired)
- day 0 10:20 — order 3 (take_profit) sell limit at 260.61 × 38: held → cancelled (parent expired)
- day 0 10:20 — ledger `reserve`: reserved 9854.16; balances after: settled 100000, unsettled 0, reserved 9854.16
- day 0 10:25 — plan 4 `orb_long` (real): entry stop_limit 111.07, stop 110.29, target 111.25, R/share 0.32, P(target) 0.3847 (uncalibrated), E[R net, lo] -0.6468; final status expired
- day 0 10:25 — sizing of plan 4: qty 90 = the smallest of risk 627, cash 810, position cap 90, liquidity 41953, bucket 115 (Kelly scale 1); binding bound position_cap
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 16 — failed: intraday.rvol_tod = 1.2837 (>= 1.5: fail); day_type.p_trend_up = 0.2667 (>= 0.35: fail)
- day 0 10:25 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:25 — order 4 (entry) buy stop_limit (stop 110.61, limit 110.64) × 90: new → expired (plan expiry)
- day 0 10:25 — order 5 (stop_loss) sell stop at 110.29 × 90: held → cancelled (parent expired)
- day 0 10:25 — order 6 (take_profit) sell limit at 111.25 × 90: held → cancelled (parent expired)
- day 0 10:25 — ledger `reserve`: reserved 9957.6; balances after: settled 100000, unsettled 0, reserved 19811.76
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0023 (>= 0.4: fail); intraday.vwap_dist_atr = 4.954 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0211 (in [0.25, 0.6]: fail); 8 times, the last at day 0 11:25
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.3929 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1295 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 5 times, the last at day 0 14:55
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.6625 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.9348 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1333 (in [0.25, 0.6]: fail); 2 times, the last at day 0 10:40
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.0189 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail)
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.3662 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.0582 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 2 times, the last at day 0 11:15
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0069 (>= 0.4: fail); intraday.vwap_dist_atr = 5.7559 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0488 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0031 (> 0: fail); 5 times, the last at day 0 14:15
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.9858 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0396 (in [0.25, 0.6]: fail); 8 times, the last at day 0 14:50
- day 0 10:40 — ledger `release`: reserved -9854.16; balances after: settled 100000, unsettled 0, reserved 9957.6
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.2642 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 8 times, the last at day 0 11:25
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6057 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0141 (in [0.25, 0.6]: fail); 11 times, the last at day 0 14:50
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6207 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.8574 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:20
- day 0 10:45 — ledger `release`: reserved -9957.6; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6203 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0278 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 6 times, the last at day 0 14:55
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3635 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9386 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2167 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail)
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.372 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9874 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2151 (in [0.25, 0.6]: fail)
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6508 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6013 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6216 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4266 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0606 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail)
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6098 (>= 0.8: fail); intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 3.7117 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0526 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -6.0822 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.965 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 4 times, the last at day 0 14:55
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 5.0497 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail)
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 4 — failed: intraday.range_30m_atr = 2.0487 (<= 2: fail); day_type.p_trend_up = 0.2741 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -2.0487 (>= -0.3: fail)
- … and 120 more steps of the same kind (`--dump` prints every row).

**Every check of risk decision 5** (rejected, day 0 14:35, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0007 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 371.06 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 172 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 86385.23 | pass |
| 16 | `bucket_envelope` | 13614.77 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10006.911 | pass |
| 19 | `sector_cap` | 0 | 30020.733 | pass |
| 20 | `gross_exposure` | 13683.88 | 70048.377 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 70.05 | 2001.3822 | pass |
| 23 | `liquidity_cap` | 0 | 66332 | pass |
| 24 | `spread_wide` | 1.8874 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 10:20, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 259.25 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 38 | 0 | pass |
| 14 | `invalid_stop` | 68 | 3 | pass |
| 15 | `insufficient_cash` | 9900.7575 | 100000 | pass |
| 16 | `bucket_envelope` | 9900.7575 | 22727.2727 | pass |
| 17 | `position_cap` | 9851.5 | 10000 | pass |
| 18 | `symbol_concentration` | 9851.5 | 10000 | pass |
| 19 | `sector_cap` | 9851.5 | 30000 | pass |
| 20 | `gross_exposure` | 9851.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 31.5576 | 2000 | pass |
| 23 | `liquidity_cap` | 38 | 69738 | pass |
| 24 | `spread_wide` | 1.9215 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -310 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| burn_in | `by_strategy` = [{entered: 1, stop: 0, strategy: {id: range_break_long, version: 1}, target: 1, timeout: 0}, {entered: 1, stop: 1, strategy: {id: vwap_pullback_long, version: 1}, target: 0, timeout: 0}], `entered` = 2, `plans` = 2, `resolved` = 2, `sessions` = 1 | `by_strategy` = [{entered: 1, stop: 0, strategy: {id: range_break_long, version: 1}, target: 1, timeout: 0}, {entered: 1, stop: 1, strategy: {id: vwap_pullback_long, version: 1}, target: 0, timeout: 0}], `entered` = 2, `plans` = 2, `resolved` = 2, `sessions` = 1 | pass | the burn-in summary: the shadow plans made, entered and resolved during the burn-in session |
| calibration | `day_offset` = 0, `hi` = 0.5483, `lo` = 0.2483, `n` = 2, `p` = 0.3983, `status` = uncalibrated, `strategy` = orb_long | `day_offset` = 0, `hi` = 0.5483, `lo` = 0.2483, `n` = 2, `p` = 0.3983, `status` = uncalibrated, `strategy` = orb_long | pass | the first reported session opens with n > 0 resolved cases |
| abstention | `code` = burn_in, rows: 0 | no abstention row with code="burn_in" (245 abstention rows in the run), rows: 0 | pass | burn-in abstentions are not reported: they belong to the burn-in session, before the first reported one |

**Why:** During burn-in every well-formed setup becomes a shadow plan with shadow_reason BurnIn and an Abstain(BurnIn); there are no real plans. The burn-in session is not reported; its summary (BurnInDone) is, and the calibration of the first reported session already has the burn-in cases.

<!-- case:abstain.burn_in end -->

<!-- case:abstain.costs_exceed_edge begin -->
### `abstain.costs_exceed_edge`

**CostsExceedEdge: the gross edge is enough but costs take it below min_edge_r**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/costs_exceed_edge.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the default configuration (no preset) with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 14 at 09:55.

```bash
artha case run abstain.costs_exceed_edge    # the expectations, pass or fail, and the output hash
artha case run abstain.costs_exceed_edge --dump abstention --symbol 14    # the rows behind them, as JSON lines
artha case run abstain.costs_exceed_edge --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — plan 1 `orb_long` (shadow): entry stop_limit 49.56, stop 49.28, target 49.67, R/share 0.13, P(target) 0.4604 (uncalibrated), E[R net, lo] -0.7308; final status shadow
- day 0 09:55 — abstention `costs_exceed_edge` of `orb_long` on symbol 14 — failed: outcome.exp_r_net_lo = -0.7308 (>= 0.05: fail); 7 times, the last at day 0 10:25
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.9687 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1711 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 6 times, the last at day 0 14:50
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.ret_open_sigma = 0.798 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.3215 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0016 (> 0: fail)
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4377 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0526 (in [0.25, 0.6]: fail); 11 times, the last at day 0 14:55
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 14 — failed: intraday.range_30m_atr = 2.0907 (<= 2: fail)
- day 0 14:05 — abstention `no_setup` of `range_break_long` on symbol 14 — failed: intraday.range_30m_atr = 2.2279 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.4951 (>= -0.3: fail); 5 times, the last at day 0 14:45
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.vwap_dist_atr = 9.0469 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0498 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 4 times, the last at day 0 14:30
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.vwap_dist_atr = 7.8045 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1086 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:25
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 14 — failed: intraday.last_vs_high_30m_atr = -0.5543 (>= -0.3: fail); 2 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 14 — failed: intraday.efficiency_30m = 0.1333 (>= 0.4: fail); 4 times, the last at day 0 15:40
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 14 — failed: intraday.efficiency_30m = 0.1556 (>= 0.4: fail); intraday.range_pos = 0.7378 (>= 0.75: fail); 2 times, the last at day 0 15:10
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 14 — failed: intraday.range_pos = 0.7067 (>= 0.75: fail); 3 times, the last at day 0 15:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = costs_exceed_edge, `day_offset` = 0, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = {absent: true}, `evidence.outcome.exp_r_net_lo.note` = >= 0.05: fail, `evidence.outcome.exp_r_net_lo.value` = -0.7308, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [outcome.exp_r_net_lo], `minute` = 25, `strategy` = orb_long, `symbol` = 14 | `code` = costs_exceed_edge, `day_offset` = 0, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = –, `evidence.outcome.exp_r_net_lo.note` = >= 0.05: fail, `evidence.outcome.exp_r_net_lo.value` = -0.7308, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [outcome.exp_r_net_lo], `minute` = 25, `strategy` = orb_long, `symbol` = 14 | pass | exp_r_gross >= min_edge_r but exp_r_net_lo < min_edge_r (0.05): the costs of the round trip take the edge away. |

**Why:** exp_r_gross >= min_edge_r but exp_r_net_lo < min_edge_r (0.05): the costs of the round trip take the edge away.

<!-- case:abstain.costs_exceed_edge end -->

<!-- case:abstain.halted begin -->
### `abstain.halted`

**Halted: a halted candidate is an abstention of every playbook of the bucket**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/halted.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight afternoon range and a break upward (the path of playbook.range_break_target). Symbol 3 is halted from 14:00 to 14:30 (a halt script).

![Scripted path of abstain.halted: price against minute of session, fills in red](../assets/cases/abstain.halted.svg)

```bash
artha case run abstain.halted    # the expectations, pass or fail, and the output hash
artha case run abstain.halted --dump abstention --symbol 3    # the rows behind them, as JSON lines
artha case run abstain.halted --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail)
- day 0 14:05 — abstention `halted` of `range_break_long` on symbol 3 — evidence candidate.eligible: rejected: Halted; 6 times, the last at day 0 14:30

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = halted, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = {absent: true}, `evidence.candidate.eligible.note` = rejected: Halted, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 275, `strategy` = range_break_long, `symbol` = 3 | `code` = halted, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = –, `evidence.candidate.eligible.note` = rejected: Halted, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 275, `strategy` = range_break_long, `symbol` = 3 | pass | while symbol 3 is halted the screener rejects it (Halted) and range_break_long abstains with Halted |
| abstention | `code` = halted, `symbol` = 3, rows: 6 | `code` = halted, `symbol` = 3, rows: 6 | pass | one abstention at each scan of the halt, 14:05 to 14:30 |
| bar | `c` = 51.16, `minute` = 285, `n` = 0, `o` = 51.16, `symbol` = 3, `v` = 0 | `c` = 51.16, `minute` = 285, `n` = 0, `o` = 51.16, `symbol` = 3, `v` = 0 | pass | a bar inside the halt has no trades (n = 0, volume 0, o = c = the previous close) |
| bar | `minute` = 301, `n` = 32, `o` = 51.28, `symbol` = 3 | `minute` = 301, `n` = 32, `o` = 51.28, `symbol` = 3 | pass | trading resumes at 14:31 |

**Why:** Row 1 of the common rules: a candidate rejected by the screener for a data reason (NotWarm, StaleData, Halted) is recorded as an abstention of every playbook eligible in the bucket, with the evidence candidate.eligible. The halt itself: the bars of a halted symbol have no trades, and trading resumes at the reopening.

<!-- case:abstain.halted end -->

<!-- case:abstain.low_confidence begin -->
### `abstain.low_confidence`

**LowConfidence: beyond max_plans_per_scan the rest of a scan's setups abstain**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/low_confidence.toml`

**Setup:** A natural run: seed 3, a 20-symbol universe, 1 session(s), the exercise preset with range_revert_long enabled (dev seed). max_plans_per_scan is 1. At 14:35 two range_break_long setups pass every rule (symbols 12 and 17). The control run restores the default cap of 6.

```bash
artha case run abstain.low_confidence    # the expectations, pass or fail, and the output hash
artha case run abstain.low_confidence --dump abstention --symbol 17    # the rows behind them, as JSON lines
artha case run abstain.low_confidence --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6466 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.5996 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6175 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4262 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0588 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9618 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:35
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 6.8649 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1586 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0055 (> 0: fail); 3 times, the last at day 0 14:10
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7811 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4848 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2075 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7038 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.6652 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 0 14:50
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8691 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 2 times, the last at day 0 14:20
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6386 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3989 (>= 0.4: fail); intraday.vwap_dist_atr = 2.1935 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0003 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.5233 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:30
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.457 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.6747 (>= -0.3: fail)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.last_vs_high_30m_atr = -1.6282 (>= -0.3: fail); 2 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6207 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3871 (>= 0.4: fail); intraday.vwap_dist_atr = 2.0233 (in [-0.3, 0.8]: fail)
- day 0 14:35 — plan 4 `range_break_long` (real): entry stop_limit 369.48, stop 367.95, target 373.08, R/share 1.71, P(target) 0.3062 (uncalibrated), E[R net, lo] -0.32; final status closed
- day 0 14:35 — plan 5 `range_break_long` (shadow): entry stop_limit 30.99, stop 30.88, target 31.24, R/share 0.12, P(target) 0.2891 (uncalibrated), E[R net, lo] -0.8759; final status shadow
- day 0 14:35 — sizing of plan 4: qty 9 = the smallest of risk 130, cash 242, position cap 27, liquidity 16504, bucket 9 (Kelly scale 1); binding bound bucket
- day 0 14:35 — abstention `low_confidence` of `range_break_long` on symbol 17 — evidence outcome.exp_r_net_lo: below the per-scan cap
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7541 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1959 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2453 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:45
- day 0 14:35 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 14:35 — order 10 (entry) buy stop_limit (stop 369.66, limit 369.75) × 9: new → filled
- day 0 14:35 — order 11 (stop_loss) sell stop at 367.95 × 0: held → new → cancelled (oco)
- day 0 14:35 — order 12 (take_profit) sell limit at 373.08 × 9: held → new → filled
- day 0 14:36 — fill of order 10 (entry): buy × 9 at 369.7 (reference 369.48, slippage 5.9543 bp, fees 0)
- day 0 14:36 — ledger `release`: reserved -3327.75; balances after: settled 90012, unsettled 0, reserved 0
- day 0 14:36 — ledger `buy`: settled -3327.3; balances after: settled 86684.7, unsettled 0, reserved 0
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.0834 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.3472 (>= -0.3: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.9024 (>= 1: fail); intraday.efficiency_30m = 0.2632 (>= 0.4: fail); day_type.p_trend_up = 0.4559 (>= 0.5: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.2698 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:10 — plan 8 `power_hour_long` (shadow): entry limit 31.24, stop 31.14, target 31.41, R/share 0.11, P(target) 0.3792 (uncalibrated), E[R net, lo] -0.8251; final status shadow
- day 0 15:10 — abstention `low_confidence` of `power_hour_long` on symbol 17 — evidence outcome.exp_r_net_lo: below the per-scan cap; 2 times, the last at day 0 15:25
- day 0 15:11 — fill of order 12 (take_profit): sell × 9 at 373.08 (reference 373.08, slippage 0 bp, fees 0.0948)
- day 0 15:11 — ledger `sell`: unsettled 3357.6252, settles on 2025-01-03; balances after: settled 77700.62, unsettled 13413.5091, reserved 0
- day 0 15:11 — trade closed by target: 9 shares, entry 369.7, exit 373.08, net 30.3252, R 1.9704
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.rvol_tod = 0.5021 (>= 1: fail); 3 times, the last at day 0 15:25
- day 0 15:30 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.efficiency_30m = 0.3741 (>= 0.4: fail); intraday.rvol_tod = 0.4985 (>= 1: fail); 3 times, the last at day 0 15:40

**Every check of risk decision 4** (approved, day 0 14:35, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0001 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 369.66 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 9 | 0 | pass |
| 14 | `invalid_stop` | 171 | 3 | pass |
| 15 | `insufficient_cash` | 3343.5747 | 90012 | pass |
| 16 | `bucket_envelope` | 13331.5747 | 13636.3636 | pass |
| 17 | `position_cap` | 3326.94 | 10000 | pass |
| 18 | `symbol_concentration` | 3326.94 | 10001.32 | pass |
| 19 | `sector_cap` | 3326.94 | 30003.96 | pass |
| 20 | `gross_exposure` | 13328.14 | 70009.24 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 54.6648 | 2000.264 | pass |
| 23 | `liquidity_cap` | 9 | 66332 | pass |
| 24 | `spread_wide` | 1.6239 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = low_confidence, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = {absent: true}, `evidence.outcome.exp_r_net_lo.note` = below the per-scan cap, `evidence.outcome.exp_r_net_lo.value` = -0.8759, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [], `minute` = 305, `strategy` = range_break_long, `symbol` = 17 | `code` = low_confidence, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = –, `evidence.outcome.exp_r_net_lo.note` = below the per-scan cap, `evidence.outcome.exp_r_net_lo.value` = -0.8759, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [], `minute` = 305, `strategy` = range_break_long, `symbol` = 17 | pass | the second range_break_long setup of the 14:35 scan, the one with the lower exp_r_net_lo, is capped |
| plan | `minute` = 305, `shadow` = false, `strategy` = range_break_long, `symbol` = 12, rows: 1 | `minute` = 305, `shadow` = false, `strategy` = range_break_long, `symbol` = 12, rows: 1 | pass | one real plan is made at that scan |
| plan (control) | `minute` = 305, `shadow` = false, rows: 2 | `minute` = 305, `shadow` = false, rows: 2 | pass | with the default cap of 6 both are made |

**Why:** Row 8: at most max_plans_per_scan new plans per scan, best exp_r_net_lo first; the rest abstain with LowConfidence (and become shadow plans when shadow plans are on).

**Try changing:** the control run is this case with `strategies.max_plans_per_scan` = 6 (its `[control]` table). The rows marked (control) above are its results; `artha case run abstain.low_confidence --dump <kind> --control` prints its rows.

<!-- case:abstain.low_confidence end -->

<!-- case:abstain.negative_edge begin -->
### `abstain.negative_edge`

**NegativeEdge: the edge is below min_edge_r before costs**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/negative_edge.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, 1 session(s), burn-in 0, the default configuration (no preset) with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 8 at 10:15.

```bash
artha case run abstain.negative_edge    # the expectations, pass or fail, and the output hash
artha case run abstain.negative_edge --dump abstention --symbol 8    # the rows behind them, as JSON lines
artha case run abstain.negative_edge --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 8 — failed: day_type.p_trend_up = 0.3295 (>= 0.35: fail); 2 times, the last at day 0 10:10
- day 0 10:15 — plan 1 `orb_long` (shadow): entry stop_limit 314.64, stop 313.28, target 315.74, R/share 0.82, P(target) 0.3594 (uncalibrated), E[R net, lo] -0.7376; final status shadow
- day 0 10:15 — abstention `negative_edge` of `orb_long` on symbol 8 — failed: outcome.exp_r_net_lo = -0.7376 (>= 0.05: fail); 2 times, the last at day 0 10:20
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.4819 (>= 1.5: fail)
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6109 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.8525 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:25
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6008 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.7142 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0559 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.vwap_dist_atr = 2.9943 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0044 (> 0: fail); 2 times, the last at day 0 14:05
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.7896 (>= 0.8: fail); intraday.vwap_dist_atr = 1.8521 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 3 times, the last at day 0 14:25
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.7604 (>= 0.8: fail); intraday.vwap_dist_atr = 1.6811 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:30
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 8 — failed: intraday.last_vs_high_30m_atr = -1.2987 (>= -0.3: fail)
- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 8 — failed: intraday.range_30m_atr = 2.126 (<= 2: fail)
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1998 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:55
- day 0 14:40 — abstention `no_setup` of `range_break_long` on symbol 8 — failed: intraday.range_30m_atr = 2.459 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.658 (>= -0.3: fail)
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.8366 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0007 (> 0: fail); 2 times, the last at day 0 14:50
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 8 — failed: intraday.efficiency_30m = 0.3814 (>= 0.4: fail); 4 times, the last at day 0 15:40
- day 0 15:05 — plan 6 `power_hour_long` (shadow): entry limit 320.85, stop 319.92, target 322.27, R/share 0.94, P(target) 0.4202 (uncalibrated), E[R net, lo] -0.516; final status shadow
- day 0 15:05 — abstention `costs_exceed_edge` of `power_hour_long` on symbol 8 — failed: outcome.exp_r_net_lo = -0.516 (>= 0.05: fail); 5 times, the last at day 0 15:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = negative_edge, `day_offset` = 0, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = {absent: true}, `evidence.outcome.exp_r_net_lo.note` = >= 0.05: fail, `evidence.outcome.exp_r_net_lo.value` = -0.7376, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [outcome.exp_r_net_lo], `minute` = 45, `strategy` = orb_long, `symbol` = 8 | `code` = negative_edge, `day_offset` = 0, `evidence.outcome.exp_r_net_lo.missing` = false, `evidence.outcome.exp_r_net_lo.norm` = –, `evidence.outcome.exp_r_net_lo.note` = >= 0.05: fail, `evidence.outcome.exp_r_net_lo.value` = -0.7376, `evidence.outcome.exp_r_net_lo.weight` = 0, `failed` = [outcome.exp_r_net_lo], `minute` = 45, `strategy` = orb_long, `symbol` = 8 | pass | exp_r_gross < min_edge_r: no edge even before costs. |

**Why:** exp_r_gross < min_edge_r: no edge even before costs.

<!-- case:abstain.negative_edge end -->

<!-- case:abstain.no_setup begin -->
### `abstain.no_setup`

**NoSetup: the playbook's setup conditions are not met**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/no_setup.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 18 at 09:55.

```bash
artha case run abstain.no_setup    # the expectations, pass or fail, and the output hash
artha case run abstain.no_setup --dump abstention --symbol 18    # the rows behind them, as JSON lines
artha case run abstain.no_setup --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — abstention `no_setup` of `orb_long` on symbol 18 — failed: intraday.rvol_tod = 1.4064 (>= 1.5: fail); 4 times, the last at day 0 10:10
- day 0 12:15 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: day_type.p_range = 0.4557 (>= 0.55: fail); intraday.adx_5m = 36.6529 (< 18: fail); intraday.range_pos = 0.205 (<= 0.2: fail); 5 times, the last at day 0 13:10
- day 0 13:15 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: day_type.p_range = 0.4911 (>= 0.55: fail); intraday.adx_5m = 22.4095 (< 18: fail); 3 times, the last at day 0 13:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = {absent: true}, `evidence.intraday.rvol_tod.note` = >= 1.5: fail, `evidence.intraday.rvol_tod.value` = 1.4064, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 25, `strategy` = orb_long, `symbol` = 18 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = –, `evidence.intraday.rvol_tod.note` = >= 1.5: fail, `evidence.intraday.rvol_tod.value` = 1.4064, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 25, `strategy` = orb_long, `symbol` = 18 | pass | NoSetup carries every forming and setup condition with its value, threshold and pass or fail. |

**Why:** NoSetup carries every forming and setup condition with its value, threshold and pass or fail.

<!-- case:abstain.no_setup end -->

<!-- case:abstain.not_warm begin -->
### `abstain.not_warm`

**NotWarm: with too little minute history the features are not warm**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/not_warm.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight afternoon range and a break upward (the path of playbook.range_break_target). market.intraday_history_days is lowered from 22 to 5.

![Scripted path of abstain.not_warm: price against minute of session, fills in red](../assets/cases/abstain.not_warm.svg)

```bash
artha case run abstain.not_warm    # the expectations, pass or fail, and the output hash
artha case run abstain.not_warm --dump abstention --symbol 3    # the rows behind them, as JSON lines
artha case run abstain.not_warm --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `not_warm` of `range_break_long` on symbol 3 — evidence candidate.eligible: rejected: NotWarm; 12 times, the last at day 0 14:55

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = not_warm, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = {absent: true}, `evidence.candidate.eligible.note` = rejected: NotWarm, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 270, `strategy` = range_break_long, `symbol` = 3 | `code` = not_warm, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = –, `evidence.candidate.eligible.note` = rejected: NotWarm, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 270, `strategy` = range_break_long, `symbol` = 3 | pass | the features need 10 sessions of minute history and 60 of daily; with 5 minute sessions they are not warm |
| plan | `symbol` = 3, rows: 0 | no plan row with symbol=3 (0 plan rows in the run), rows: 0 | pass | no plan is made |

**Why:** quality.warm needs WARM_MINUTE_SESSIONS = 10 sessions of minute bars and WARM_DAILY_SESSIONS = 60 daily bars; the screener rejects a symbol that is not warm, and row 1 records NotWarm.

<!-- case:abstain.not_warm end -->

<!-- case:abstain.outside_bucket begin -->
### `abstain.outside_bucket`

**No playbook records anything outside its bucket: AbstainCode::OutsideBucket is unused**

**Shows:** [docs/08-strategies-and-plans.md#2-time-buckets](../08-strategies-and-plans.md#2-time-buckets) · **Level:** run · **Case file:** `cases/abstain/outside_bucket.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight afternoon range and a break upward (the path of playbook.range_break_target).

![Scripted path of abstain.outside_bucket: price against minute of session, fills in red](../assets/cases/abstain.outside_bucket.svg)

```bash
artha case run abstain.outside_bucket    # the expectations, pass or fail, and the output hash
artha case run abstain.outside_bucket --dump abstention    # the rows behind them, as JSON lines
artha case run abstain.outside_bucket --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status closed
- day 0 14:20 — sizing of plan 1: qty 195 = the smallest of risk 1753, cash 1942, position cap 195, liquidity 10604, bucket 264 (Kelly scale 1); binding bound position_cap
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy stop_limit (stop 51.22, limit 51.23) × 195: new → filled
- day 0 14:20 — order 2 (stop_loss) sell stop at 51.13 × 0: held → new → cancelled (oco)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.4 × 195: held → new → filled
- day 0 14:20 — ledger `reserve`: reserved 9989.85; balances after: settled 100000, unsettled 0, reserved 9989.85
- day 0 14:25 — fill of order 1 (entry): buy × 195 at 51.23 (reference 51.21, slippage 3.9055 bp, fees 0); its bar 14:24–14:25: open 51.22, high 51.23, low 51.22, close 51.23, volume 4503
- day 0 14:25 — ledger `release`: reserved -9989.85; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:25 — ledger `buy`: settled -9989.85; balances after: settled 90010.15, unsettled 0, reserved 0
- day 0 14:36 — fill of order 3 (take_profit): sell × 195 at 51.4 (reference 51.4, slippage 0 bp, fees 0.311); its bar 14:35–14:36: open 51.41, high 51.44, low 51.41, close 51.44, volume 5938
- day 0 14:36 — ledger `sell`: unsettled 10022.689, settles on 2025-01-03; balances after: settled 90010.15, unsettled 10022.689, reserved 0
- day 0 14:36 — trade closed by target: 195 shares, entry 51.23, exit 51.4, net 32.839, R 1.8712

**Every check of risk decision 1** (approved, day 0 14:20, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 51.22 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 195 | 0 | pass |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 10037.8395 | 100000 | pass |
| 16 | `bucket_envelope` | 10037.8395 | 13636.3636 | pass |
| 17 | `position_cap` | 9987.9 | 10000 | pass |
| 18 | `symbol_concentration` | 9987.9 | 10000 | pass |
| 19 | `sector_cap` | 9987.9 | 30000 | pass |
| 20 | `gross_exposure` | 9987.9 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 27.7951 | 2000 | pass |
| 23 | `liquidity_cap` | 195 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = outside_bucket, rows: 0 | no abstention row with code="outside_bucket" (6 abstention rows in the run), rows: 0 | pass | no abstention with code outside_bucket |
| abstention | `minute` = 270, `strategy` = range_break_long, `symbol` = 3 | `minute` = 270, `strategy` = range_break_long, `symbol` = 3 | pass | range_break_long's first record on symbol 3 is in the afternoon bucket (from 14:00) |
| abstention | `minute` = {max: 269}, `strategy` = range_break_long, rows: 0 | `minute` = 270, `strategy` = range_break_long, rows: 0 | pass | before 14:00 range_break_long records nothing on any symbol |

**Why:** A playbook outside its bucket skips (the registry only asks the playbooks of the current bucket, and each playbook checks its own windows), so nothing is recorded. OutsideBucket exists in the frozen AbstainCode enum but no Phase 1 rule produces it; see findings.md.

<!-- case:abstain.outside_bucket end -->

<!-- case:abstain.regime_blocked begin -->
### `abstain.regime_blocked`

**RegimeBlocked: P(Stress) is at or above stress_block while the regime is warm**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/regime_blocked.toml`

**Setup:** A natural session: seed 26, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 7 at 09:45.

```bash
artha case run abstain.regime_blocked    # the expectations, pass or fail, and the output hash
artha case run abstain.regime_blocked --dump abstention --symbol 7    # the rows behind them, as JSON lines
artha case run abstain.regime_blocked --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `regime_blocked` of `orb_long` on symbol 7 — failed: regime.p_stress = 0.7145 (< 0.5: fail); 5 times, the last at day 0 10:25
- day 0 14:00 — abstention `regime_blocked` of `vwap_pullback_long` on symbol 7 — failed: regime.p_stress = 0.7096 (< 0.5: fail); 12 times, the last at day 0 14:55
- day 0 14:05 — abstention `regime_blocked` of `range_break_long` on symbol 7 — failed: regime.p_stress = 0.7079 (< 0.5: fail); 3 times, the last at day 0 14:40
- day 0 15:00 — abstention `regime_blocked` of `power_hour_long` on symbol 7 — failed: regime.p_stress = 0.7112 (< 0.5: fail); 9 times, the last at day 0 15:40

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = regime_blocked, `day_offset` = 0, `evidence.regime.p_stress.missing` = false, `evidence.regime.p_stress.norm` = {absent: true}, `evidence.regime.p_stress.note` = < 0.5: fail, `evidence.regime.p_stress.value` = 0.7145, `evidence.regime.p_stress.weight` = 0, `failed` = [regime.p_stress], `minute` = 15, `strategy` = orb_long, `symbol` = 7 | `code` = regime_blocked, `day_offset` = 0, `evidence.regime.p_stress.missing` = false, `evidence.regime.p_stress.norm` = –, `evidence.regime.p_stress.note` = < 0.5: fail, `evidence.regime.p_stress.value` = 0.7145, `evidence.regime.p_stress.weight` = 0, `failed` = [regime.p_stress], `minute` = 15, `strategy` = orb_long, `symbol` = 7 | pass | The market regime model gives P(Stress) >= 0.5 and is warm, so no playbook proposes. |

**Why:** The market regime model gives P(Stress) >= 0.5 and is warm, so no playbook proposes.

<!-- case:abstain.regime_blocked end -->

<!-- case:abstain.stale_data begin -->
### `abstain.stale_data`

**StaleData: the first bar after a gap in a symbol's data marks it stale for that scan**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/abstain/stale_data.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight afternoon range and a break upward (the path of playbook.range_break_target). The bars of symbol 3 from 13:59 to 14:28 are withheld (a stale script).

![Scripted path of abstain.stale_data: price against minute of session, fills in red](../assets/cases/abstain.stale_data.svg)

```bash
artha case run abstain.stale_data    # the expectations, pass or fail, and the output hash
artha case run abstain.stale_data --dump abstention --symbol 3    # the rows behind them, as JSON lines
artha case run abstain.stale_data --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.4915 (>= -0.3: fail); 6 times, the last at day 0 14:25
- day 0 14:30 — abstention `stale_data` of `range_break_long` on symbol 3 — evidence candidate.eligible: rejected: StaleData

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = stale_data, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = {absent: true}, `evidence.candidate.eligible.note` = rejected: StaleData, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 300, `strategy` = range_break_long, `symbol` = 3 | `code` = stale_data, `evidence.candidate.eligible.missing` = false, `evidence.candidate.eligible.norm` = –, `evidence.candidate.eligible.note` = rejected: StaleData, `evidence.candidate.eligible.value` = 0, `evidence.candidate.eligible.weight` = 0, `failed` = [], `minute` = 300, `strategy` = range_break_long, `symbol` = 3 | pass | at 14:30 the first bar after the gap (14:29) has arrived with 30 bars missing: the features are stale and range_break_long abstains with StaleData |
| abstention | `code` = stale_data, `symbol` = 3, rows: 1 | `code` = stale_data, `symbol` = 3, rows: 1 | pass | only that scan: the next bar clears the flag |
| bar | `minute` = 280, `symbol` = 3, rows: 0 | `minute` = -150, `symbol` = 3, rows: 0 | pass | no bar of symbol 3 is delivered between 13:59 and 14:28 |

**Why:** The features mark a symbol stale on the bar that arrives after missing bars (quality.stale = missing > 0); the screener then rejects it with StaleData and row 1 records the abstention. While no bar arrives at all, the features keep their last state: the risk gate's StaleData check, which uses the age of the quote and features, is what blocks an entry then (risk.stale_data). See findings.md.

<!-- case:abstain.stale_data end -->

