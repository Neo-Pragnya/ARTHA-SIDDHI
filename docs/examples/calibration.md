# Cases: calibration

A playbook's raw probability of reaching its target (`p_raw`, from the outcome simulation of [07 §6](../07-siddhi-inference.md#6-outcome-of-a-plan)) is not trusted as it stands. It is mapped through a **calibration map** fitted on resolved cases: earlier plans, real and shadow, whose outcome is known ([07 §7](../07-siddhi-inference.md#7-calibration)). A map has three states:

| Status | When | What `p` is |
|---|---|---|
| `uncalibrated` | fewer than `cal_min_cases` pooled cases (default 20) | the raw probability moved by a level correction that grows with the cases, ± 0.15 |
| `shrunk` | between `cal_min_cases` and `cal_full_cases` (default 100) | the isotonic estimate pulled toward the base rate, with a widened Wilson interval |
| `calibrated` | at least `cal_full_cases` | the isotonic estimate |

Maps are fitted at session open and frozen for the session. A plan therefore never uses a case resolved on its own session.

The cases show a map moving through the three states over a few sessions (with the thresholds lowered so it fits in four sessions), the interval narrowing as cases accumulate, and a playbook offset ([07 §7.2](../07-siddhi-inference.md#72-map-for-ptarget)). The offset is a unit case, because the condition needs a hand-built case set.

**Try it yourself:** `artha case run calibration.life_cycle --dump calibration` prints every map state with its `n`, `p`, interval and status at each session open.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:calibration.interval_narrowing begin -->
### `calibration.interval_narrowing`

**The Shrunk interval narrows as resolved cases accumulate**

**Shows:** [docs/07-siddhi-inference.md#72-map-for-ptarget](../07-siddhi-inference.md#72-map-for-ptarget) · **Level:** run · **Case file:** `cases/calibration/interval_narrowing.toml`

**Setup:** Seed 3, a 30-symbol universe, the exercise preset with the default playbooks, five burn-in sessions and four reported sessions (dev seed). cal_min_cases is lowered from 20 to 5 and cal_full_cases (n_cal) from 100 to 60, so that the pooled map is Shrunk from the first reported session and stays Shrunk.

```bash
artha case run calibration.interval_narrowing    # the expectations, pass or fail, and the output hash
artha case run calibration.interval_narrowing --dump calibration    # the rows behind them, as JSON lines
artha case run calibration.interval_narrowing --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0004 (>= 0.35: fail); day_type.p_spike_fade = 0.9995 (<= 0.35: fail); 8 times, the last at day 0 10:25
- day 0 10:00 — plan 31 `orb_long` (real): entry stop_limit 435.88, stop 432.73, target 442.24, R/share 3.17, P(target) 0.6057 (shrunk), E[R net, lo] -0.5079; final status expired
- day 0 10:00 — sizing of plan 31: qty 22 = the smallest of risk 70, cash 228, position cap 22, liquidity 23795, bucket 51 (Kelly scale 1); binding bound position_cap
- day 0 10:00 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy stop_limit (stop 435.9, limit 436.19) × 22: new → expired (plan expiry)
- day 0 10:00 — order 2 (stop_loss) sell stop at 432.73 × 22: held → cancelled (parent expired)
- day 0 10:00 — order 3 (take_profit) sell limit at 442.24 × 22: held → cancelled (parent expired)
- day 0 10:00 — ledger `reserve`: reserved 9596.18; balances after: settled 100000, unsettled 0, reserved 9596.18
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 27 — failed: day_type.p_spike_fade = 0.4503 (<= 0.35: fail); 2 times, the last at day 0 10:25
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.2616 (>= 0.35: fail); 9 times, the last at day 2 10:25
- day 0 10:20 — ledger `release`: reserved -9596.18; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 7 — failed: day_type.p_trend_up = 0.2734 (>= 0.35: fail)
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 9 — failed: intraday.rvol_tod = 1.4613 (>= 1.5: fail); day_type.p_trend_up = 0.2659 (>= 0.35: fail)
- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.1371 (in [0, 0.8]: fail); 5 times, the last at day 0 10:50
- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 1.0822 (in [0, 0.8]: fail); 6 times, the last at day 0 11:20
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0168 (>= 0.4: fail); intraday.vwap_dist_atr = 4.9785 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0074 (in [0.25, 0.6]: fail); 24 times, the last at day 2 14:55
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.1525 (>= 0.4: fail); intraday.vwap_dist_atr = 4.7413 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.001 (in [0.25, 0.6]: fail); 9 times, the last at day 3 11:15
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail)
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2855 (>= 0.4: fail); intraday.vwap_dist_atr = 4.6235 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0496 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 3 11:05
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0375 (>= 0.4: fail); intraday.vwap_dist_atr = 5.6931 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0465 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 15 times, the last at day 2 14:45
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.3592 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0063 (in [0.25, 0.6]: fail); 10 times, the last at day 3 14:55
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.9486 (in [0, 0.8]: fail)
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8065 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1007 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.003 (> 0: fail); 5 times, the last at day 3 11:25
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.5594 (in [0, 0.8]: fail); 7 times, the last at day 0 11:25
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.vwap_dist_atr = -0.7243 (in [0, 0.8]: fail); 4 times, the last at day 0 11:10
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.1976 (in [0, 0.8]: fail)
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.4891 (in [0, 0.8]: fail); 6 times, the last at day 0 11:25
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.1512 (>= 0.4: fail); intraday.lod_age_min = 19 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.7741 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail)
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.1215 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.3791 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 3 times, the last at day 0 11:25
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.4913 (in [0, 0.8]: fail); 2 times, the last at day 1 10:50
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: plan.r_atr = 3.4364 (in [0.4, 3]: fail)
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.4797 (in [0, 0.8]: fail); 9 times, the last at day 1 11:25
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.5161 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.vwap_dist_atr = 4.8524 (in [0, 0.8]: fail)
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 26 — failed: day_type.p_trend_up = 0.0022 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.9739 (>= -0.3: fail); 2 times, the last at day 0 14:30
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 4.4057 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.002 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.vwap_dist_atr = 7.5076 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1144 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail); 8 times, the last at day 0 14:50
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0039 (>= 0.4: fail); intraday.vwap_dist_atr = -0.8898 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0036 (> 0: fail); 4 times, the last at day 0 14:15
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 24 — failed: intraday.ret_open_sigma = 0.7014 (>= 0.8: fail); day_type.p_trend_up = 0.211 (>= 0.4: fail); intraday.vwap_dist_atr = 4.4685 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1281 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0023 (> 0: fail); 3 times, the last at day 0 14:10
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 3.1558 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0081 (> 0: fail); 5 times, the last at day 0 14:40
- … and 472 more steps of the same kind (`--dump` prints every row).

**Every check of risk decision 4** (rejected, day 0 15:30, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0025 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 472.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 341 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 81502.92 | pass |
| 16 | `bucket_envelope` | 8863.12 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10025.1132 | pass |
| 19 | `sector_cap` | 0 | 30075.3396 | pass |
| 20 | `gross_exposure` | 0 | 70175.7925 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2005.0226 | pass |
| 23 | `liquidity_cap` | 0 | 23795 | pass |
| 24 | `spread_wide` | 3.178 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -15 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 10:00, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 435.9 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 22 | 0 | pass |
| 14 | `invalid_stop` | 317 | 3 | pass |
| 15 | `insufficient_cash` | 9637.749 | 100000 | pass |
| 16 | `bucket_envelope` | 9637.749 | 22727.2727 | pass |
| 17 | `position_cap` | 9589.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9589.8 | 10000 | pass |
| 19 | `sector_cap` | 9589.8 | 30000 | pass |
| 20 | `gross_exposure` | 9589.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 77.6507 | 2000 | pass |
| 23 | `liquidity_cap` | 22 | 23795 | pass |
| 24 | `spread_wide` | 3.6707 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -330 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| calibration | `day_offset` = 0, `hi` = 0.8556, `lo` = 0.3716, `n` = 27, `p` = 0.6136, `status` = shrunk, `strategy` = power_hour_long | `day_offset` = 0, `hi` = 0.8556, `lo` = 0.3716, `n` = 27, `p` = 0.6136, `status` = shrunk, `strategy` = power_hour_long | pass | the first power_hour_long plan of session 1 |
| calibration | `day_offset` = 1, `hi` = 0.83, `lo` = 0.4517, `n` = 33, `p` = 0.6409, `status` = shrunk, `strategy` = power_hour_long | `day_offset` = 1, `hi` = 0.83, `lo` = 0.4517, `n` = 33, `p` = 0.6409, `status` = shrunk, `strategy` = power_hour_long | pass | the first power_hour_long plan of session 2 |

**Why:** A Shrunk interval is the Wilson interval widened by sqrt(n_cal / n): with n_cal = 60 the factor is 1.49 at 27 cases and 1.35 at 33, and the interval narrows as n grows.

<!-- case:calibration.interval_narrowing end -->

<!-- case:calibration.life_cycle begin -->
### `calibration.life_cycle`

**A calibration map going Uncalibrated -> Shrunk -> Calibrated over a run**

**Shows:** [docs/07-siddhi-inference.md#72-map-for-ptarget](../07-siddhi-inference.md#72-map-for-ptarget) · **Level:** run · **Case file:** `cases/calibration/life_cycle.toml`

**Setup:** A natural run: seed 3, a 20-symbol universe, 4 session(s), the exercise preset and the default playbooks (dev seed). One burn-in session. The thresholds are lowered so that the life cycle fits in four sessions: cal_min_cases 5 (default 20), cal_full_cases 12 (default 100), cal_block_min 4 (default 20).

```bash
artha case run calibration.life_cycle    # the expectations, pass or fail, and the output hash
artha case run calibration.life_cycle --dump calibration    # the rows behind them, as JSON lines
artha case run calibration.life_cycle --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0001 (>= 0.35: fail); day_type.p_spike_fade = 0.9999 (<= 0.35: fail); 8 times, the last at day 0 10:25
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 8 — failed: day_type.p_trend_up = 0.281 (>= 0.35: fail); 4 times, the last at day 1 09:45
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
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0023 (>= 0.4: fail); intraday.vwap_dist_atr = 4.954 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0211 (in [0.25, 0.6]: fail); 15 times, the last at day 3 14:45
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.3929 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1295 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 11 times, the last at day 3 10:50
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.6625 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.9348 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1333 (in [0.25, 0.6]: fail); 5 times, the last at day 1 11:15
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.0189 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail)
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.3662 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.0582 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 2 times, the last at day 0 11:15
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0069 (>= 0.4: fail); intraday.vwap_dist_atr = 5.7559 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0488 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0031 (> 0: fail); 6 times, the last at day 3 14:30
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.9858 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0396 (in [0.25, 0.6]: fail); 21 times, the last at day 3 11:00
- day 0 10:40 — ledger `release`: reserved -9854.16; balances after: settled 100000, unsettled 0, reserved 9957.6
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.2642 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 8 times, the last at day 0 11:25
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6057 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0141 (in [0.25, 0.6]: fail); 16 times, the last at day 1 14:25
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6207 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.8574 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 5 times, the last at day 1 11:10
- day 0 10:45 — ledger `release`: reserved -9957.6; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6203 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0278 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 7 times, the last at day 1 14:10
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3635 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9386 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2167 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 2 times, the last at day 1 14:10
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.372 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9874 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2151 (in [0.25, 0.6]: fail)
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6508 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6013 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 5 times, the last at day 2 10:40
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6216 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4266 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0606 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail); 2 times, the last at day 2 11:05
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6098 (>= 0.8: fail); intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 3.7117 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0526 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 2 times, the last at day 1 11:15
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -6.0822 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.965 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 12 times, the last at day 3 10:45
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 5.0497 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 7 times, the last at day 3 11:20
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 4 — failed: intraday.range_30m_atr = 2.0487 (<= 2: fail); day_type.p_trend_up = 0.2741 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -2.0487 (>= -0.3: fail); 2 times, the last at day 3 14:40
- … and 590 more steps of the same kind (`--dump` prints every row).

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
| calibration | `day_offset` = 0, `hi` = 0.5483, `lo` = 0.2483, `n` = 2, `p` = 0.3983, `raw` = 0.3701, `status` = uncalibrated, `strategy` = orb_long | `day_offset` = 0, `hi` = 0.5483, `lo` = 0.2483, `n` = 2, `p` = 0.3983, `raw` = 0.3701, `status` = uncalibrated, `strategy` = orb_long | pass | session 1 |
| calibration | `day_offset` = 1, `hi` = 1, `lo` = 0.6123, `n` = 10, `p` = 0.8333, `raw` = 0.4224, `status` = shrunk, `strategy` = orb_long | `day_offset` = 1, `hi` = 1, `lo` = 0.6123, `n` = 10, `p` = 0.8333, `raw` = 0.4224, `status` = shrunk, `strategy` = orb_long | pass | session 2 |
| calibration | `day_offset` = 2, `hi` = 0.644, `lo` = 0.22, `n` = 19, `p` = 0.4545, `raw` = 0.3945, `status` = calibrated, `strategy` = orb_long | `day_offset` = 2, `hi` = 0.644, `lo` = 0.22, `n` = 19, `p` = 0.4545, `raw` = 0.3945, `status` = calibrated, `strategy` = orb_long | pass | session 3 |

**Why:** Below cal_min_cases resolved cases the map is Uncalibrated (the raw probability with the level correction); from cal_min_cases it is Shrunk towards the base rate with k = 50; from cal_full_cases it is Calibrated (isotonic, Wilson interval of its block).

<!-- case:calibration.life_cycle end -->

<!-- case:calibration.playbook_offset begin -->
### `calibration.playbook_offset`

**A playbook offset moves a strategy with few cases away from the pooled map**

**Shows:** [docs/07-siddhi-inference.md#72-map-for-ptarget](../07-siddhi-inference.md#72-map-for-ptarget) · **Level:** unit · **Case file:** `cases/calibration/playbook_offset.toml`

**Why a unit case:** The kernel fits the offsets at each session open but emits no evidence of them, and no configuration switches them off for a paired comparison; the unit function fits siddhi-models' Calibrator on constructed cases and reads the offsets.

**Setup:** 130 resolved cases: 120 of strategy a with a target rate close to their raw probability, 10 of strategy b at p_raw 0.4 of which 9 hit. Default calibration settings.

```bash
artha case run calibration.playbook_offset    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "hi": 0.47017252921399155,
    "lo": 0.2197982182342417,
    "n": 120,
    "p": 0.3333333333333333,
    "status": "calibrated",
    "step": "calibrate a",
    "strategy": "a"
  },
  {
    "hi": 1.0,
    "lo": 0.06404602795610609,
    "n": 130,
    "p": 0.4853658536585366,
    "status": "calibrated",
    "step": "calibrate b",
    "strategy": "b"
  },
  {
    "hi": 0.5628841855692561,
    "lo": 0.3957533450292769,
    "n": 130,
    "p": 0.4024390243902439,
    "status": "calibrated",
    "step": "calibrate c",
    "strategy": "c"
  },
  {
    "delta": 0.4975609756097561,
    "n": 10,
    "step": "offset",
    "strategy": "b",
    "weight": 0.16666666666666666
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `hi` = 0.4702, `lo` = 0.2198, `n` = 120, `p` = 0.3333, `status` = calibrated, `step` = calibrate a | `hi` = 0.4702, `lo` = 0.2198, `n` = 120, `p` = 0.3333, `status` = calibrated, `step` = calibrate a | pass | strategy a has 120 cases: its own map |
| unit (unit) | `delta` = 0.4976, `n` = 10, `step` = offset, `strategy` = b, `weight` = 0.1667 | `delta` = 0.4976, `n` = 10, `step` = offset, `strategy` = b, `weight` = 0.1667 | pass | strategy b: 10 cases, 9 hits at p_raw 0.4; delta = its rate minus the mean pooled probability of its cases; weight n/(n+50) |
| unit (unit) | `hi` = 1, `lo` = 0.064, `n` = 130, `p` = 0.4854, `status` = calibrated, `step` = calibrate b | `hi` = 1, `lo` = 0.064, `n` = 130, `p` = 0.4854, `status` = calibrated, `step` = calibrate b | pass | b's probability is the pooled one plus weight x delta, its interval widened by (1 - weight) x \|delta\| |
| unit (unit) | `hi` = 0.5629, `lo` = 0.3958, `n` = 130, `p` = 0.4024, `status` = calibrated, `step` = calibrate c | `hi` = 0.5629, `lo` = 0.3958, `n` = 130, `p` = 0.4024, `status` = calibrated, `step` = calibrate c | pass | strategy c has no case: the pooled map |

**Why:** p = clip(p_pool(p_raw) + w_s x delta_s, 0.01, 0.99), w_s = n_s / (n_s + 50). No run exposes the offset as evidence, so the unit function fits the calibrator on constructed cases.

<!-- case:calibration.playbook_offset end -->

