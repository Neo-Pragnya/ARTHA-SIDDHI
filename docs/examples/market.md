# Cases: the synthetic market and what inference sees of it

These cases show the market generator ([05](../05-mock-market.md)) and the inference that reads it ([07](../07-siddhi-inference.md)) side by side. The generator knows the truth of each session: its regime, its day type, its episodes. The kernel never sees it. The truth is stored beside the run so the cases can compare the two:

- **Regimes** (bull, bear, chop, stress): the regime posterior at the open and late in the day, against the session's hidden regime ([07 §3](../07-siddhi-inference.md#3-market-regime)). The posterior need not agree with the label. How often it does is a measurement for the truth report, not a rule.
- **Day types** (trend up, trend down, range, spike-fade, plunge-recover): the day-type posterior through the session against the true type ([07 §4.3](../07-siddhi-inference.md#43-posterior)).
- **Scripts** ([05 §9](../05-mock-market.md#9-determinism-addressing-and-the-provider)): data faults (dropped, duplicated, swapped and invalid bars, and what the kernel does with each), the pump pattern and its score, an early close and how the buckets move with it.

Most of these cases follow natural sessions chosen from development seeds by their truth label. The truth is read after the run, so choosing a seed by its label shows inference nothing in advance.

**Try it yourself:** `artha case run market.regime_bull --dump regime` prints the regime posterior every five minutes with the truth beside it (79 rows), and `--dump day_type` does the same for day types.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:market.data_faults begin -->
### `market.data_faults`

**Data faults at the provider boundary: dropped, duplicated, reordered and invalid bars**

**Shows:** [docs/05-mock-market.md#9-determinism-addressing-and-the-provider](../05-mock-market.md#9-determinism-addressing-and-the-provider) · **Level:** run · **Case file:** `cases/market/data_faults.toml`

**Setup:** Seed 3, a 20-symbol universe, one session, the exercise preset; a data_faults script at a rate of 1 % per bar: each faulty bar is dropped, duplicated, swapped with the next symbol's bar or made invalid, with equal odds.

```bash
artha case run market.data_faults    # the expectations, pass or fail, and the output hash
artha case run market.data_faults --dump fault --symbol 14    # the rows behind them, as JSON lines
artha case run market.data_faults --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:35 — abstention `stale_data` of `orb_long` on symbol 5 — evidence candidate.eligible: rejected: StaleData
- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0337 (>= 0.35: fail); day_type.p_spike_fade = 0.9511 (<= 0.35: fail)
- day 0 10:15 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.3283 (>= 0.35: fail)
- day 0 10:20 — plan 2 `orb_long` (real): entry stop_limit 91.15, stop 90.69, target 91.5, R/share 0.27, P(target) 0.3423 (uncalibrated), E[R net, lo] -0.7728; final status expired
- day 0 10:20 — sizing of plan 2: qty 109 = the smallest of risk 739, cash 987, position cap 109, liquidity 50563, bucket 142 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 4 (entry) buy stop_limit (stop 90.96, limit 90.99) × 109: new → expired (plan expiry)
- day 0 10:20 — order 5 (stop_loss) sell stop at 90.69 × 109: held → cancelled (parent expired)
- day 0 10:20 — order 6 (take_profit) sell limit at 91.5 × 109: held → cancelled (parent expired)
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.ret_open_sigma = 0.6015 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 0.9488 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1263 (in [0.25, 0.6]: fail)
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.0169 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 6 times, the last at day 0 11:25
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.7542 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1232 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0041 (> 0: fail); 4 times, the last at day 0 11:20
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.ret_open_sigma = 0.7807 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.4754 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2394 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0043 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.vwap_dist_atr = 9.3061 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1187 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0032 (> 0: fail); 8 times, the last at day 0 14:55
- day 0 14:00 — abstention `stale_data` of `range_break_long` on symbol 14 — evidence candidate.eligible: rejected: StaleData
- day 0 14:00 — abstention `stale_data` of `vwap_pullback_long` on symbol 14 — evidence candidate.eligible: rejected: StaleData
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.vwap_dist_atr = 7.0648 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0008 (> 0: fail)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 5 — failed: intraday.range_30m_atr = 2.3997 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.8729 (>= -0.3: fail); 4 times, the last at day 0 14:55
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 9 — failed: intraday.ret_open_sigma = 0.4017 (>= 0.5: fail); day_type.p_trend_up = 0.3014 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.9102 (>= -0.3: fail); 2 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.vwap_dist_atr = 7.6714 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2302 (in [0.25, 0.6]: fail); 3 times, the last at day 0 14:45
- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 5 — failed: intraday.last_vs_high_30m_atr = -0.5314 (>= -0.3: fail); 2 times, the last at day 0 14:40
- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 9 — failed: day_type.p_trend_up = 0.3245 (>= 0.35: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 9 — failed: intraday.ret_open_sigma = 0.6241 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3427 (>= 0.4: fail); intraday.vwap_dist_atr = 2.8857 (in [-0.3, 0.8]: fail)
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 9 — failed: intraday.range_30m_atr = 2.4037 (<= 2: fail); day_type.p_trend_up = 0.3134 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.2943 (>= -0.3: fail); 2 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0.1975 (>= 0.4: fail); 4 times, the last at day 0 15:40
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 9 — failed: intraday.ret_open_sigma = 0.8631 (>= 1: fail); intraday.efficiency_30m = 0.3253 (>= 0.4: fail); day_type.p_trend_up = 0.3884 (>= 0.5: fail); intraday.rvol_tod = 0.9509 (>= 1: fail); 5 times, the last at day 0 15:35
- day 0 15:10 — plan 7 `power_hour_long` (real): entry limit 93.93, stop 93.65, target 94.37, R/share 0.29, P(target) 0.4441 (uncalibrated), E[R net, lo] -0.4834; final status rejected
- day 0 15:10 — sizing of plan 7: qty 0 = the smallest of risk 690, cash 823, position cap 106, liquidity 47632, bucket 1 (Kelly scale 1); binding bound min_notional
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 9 — failed: day_type.p_trend_up = 0.4255 (>= 0.5: fail); intraday.rvol_tod = 0.9575 (>= 1: fail)
- day 0 15:10 — risk decision 7 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:15 — plan 8 `power_hour_long` (real): entry limit 94.05, stop 93.77, target 94.49, R/share 0.29, P(target) 0.4231 (uncalibrated), E[R net, lo] -0.4978; final status rejected
- day 0 15:15 — sizing of plan 8: qty 0 = the smallest of risk 689, cash 821, position cap 106, liquidity 47425, bucket 1 (Kelly scale 1); binding bound min_notional
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 9 — failed: intraday.efficiency_30m = 0.3516 (>= 0.4: fail); day_type.p_trend_up = 0.4224 (>= 0.5: fail); intraday.rvol_tod = 0.9627 (>= 1: fail); 2 times, the last at day 0 15:40
- day 0 15:15 — risk decision 8 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:20 — plan 9 `power_hour_long` (real): entry limit 93.98, stop 93.71, target 94.41, R/share 0.28, P(target) 0.394 (uncalibrated), E[R net, lo] -0.58; final status rejected
- day 0 15:20 — sizing of plan 9: qty 0 = the smallest of risk 689, cash 822, position cap 106, liquidity 47314, bucket 1 (Kelly scale 1); binding bound min_notional
- day 0 15:20 — risk decision 9 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 10 `power_hour_long` (real): entry limit 94.14, stop 93.87, target 94.57, R/share 0.28, P(target) 0.3628 (uncalibrated), E[R net, lo] -0.5548; final status rejected
- day 0 15:25 — sizing of plan 10: qty 0 = the smallest of risk 708, cash 821, position cap 106, liquidity 47472, bucket 1 (Kelly scale 1); binding bound min_notional
- day 0 15:25 — risk decision 10 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- … and 3 more steps of the same kind (`--dump` prints every row).

**Every check of risk decision 7** (rejected, day 0 15:10, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0012 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 93.94 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 29 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 77700.62 | pass |
| 16 | `bucket_envelope` | 8984.08 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10011.7774 | pass |
| 19 | `sector_cap` | 0 | 30035.3322 | pass |
| 20 | `gross_exposure` | 12361.27 | 70082.4417 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 42.07 | 2002.3555 | pass |
| 23 | `liquidity_cap` | 0 | 50563 | pass |
| 24 | `spread_wide` | 2.1292 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -35 | 0 | pass |

**Every check of risk decision 2** (approved, day 0 10:20, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 90.96 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 109 | 0 | pass |
| 14 | `invalid_stop` | 27 | 3 | pass |
| 15 | `insufficient_cash` | 9964.2132 | 90260.11 | pass |
| 16 | `bucket_envelope` | 19704.1032 | 22727.2727 | pass |
| 17 | `position_cap` | 9914.64 | 10000 | pass |
| 18 | `symbol_concentration` | 9914.64 | 10000 | pass |
| 19 | `sector_cap` | 9914.64 | 30000 | pass |
| 20 | `gross_exposure` | 19654.53 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 67.808 | 2000 | pass |
| 23 | `liquidity_cap` | 109 | 50563 | pass |
| 24 | `spread_wide` | 2.1942 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -310 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fault | `code` = duplicate_bar, `detail` = second bar at 2025-01-02T12:08:00.000Z, `minute` = -141, `symbol` = 14 | `code` = duplicate_bar, `detail` = second bar at 2025-01-02T12:08:00.000Z, `minute` = -141, `symbol` = 14 | pass | a duplicated bar: the second copy is dropped and reported as duplicate_bar |
| fault | `code` = bar_range_inverted, `detail` = invalid bar at 2025-01-02T12:38:00.000Z, `minute` = -111, `symbol` = 9 | `code` = bar_range_inverted, `detail` = invalid bar at 2025-01-02T12:38:00.000Z, `minute` = -111, `symbol` = 9 | pass | an invalid bar (high below low) is refused and reported with the validation code |
| fault | `code` = out_of_order_bar, rows: 0 | no fault row with code="out_of_order_bar" (48 fault rows in the run), rows: 0 | pass | a reordered batch (two symbols swapped) is not a fault: the kernel sorts each minute's bars by symbol |
| abstention | `code` = stale_data, `minute` = 5, `strategy` = orb_long, `symbol` = 5 | `code` = stale_data, `minute` = 5, `strategy` = orb_long, `symbol` = 5 | pass | a dropped bar is not reported by itself; the next bar of that symbol arrives after a gap, the features are stale and the playbooks abstain with StaleData |
| run | `invariant_failures` = 0, `status` = completed | `invariant_failures` = 0, `status` = completed | pass | the run completes with no invariant failure |

**Why:** The kernel checks every minute batch: a bar of an unknown symbol, of another minute or failing validation is refused, a second bar of a symbol is refused, each with a DataFault event; the kept bars are sorted by symbol. A dropped bar leaves a gap that the features see as a stale symbol.

<!-- case:market.data_faults end -->

<!-- case:market.day_type_plunge_recover begin -->
### `market.day_type_plunge_recover`

**A plunge-recover day: the day-type posterior through the session against the truth label**

**Shows:** [docs/07-siddhi-inference.md#43-posterior](../07-siddhi-inference.md#43-posterior) · **Level:** run · **Case file:** `cases/market/day_type_plunge_recover.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). The case follows symbol 10.

```bash
artha case run market.day_type_plunge_recover    # the expectations, pass or fail, and the output hash
artha case run market.day_type_plunge_recover --dump truth --symbol 10    # the rows behind them, as JSON lines
artha case run market.day_type_plunge_recover --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.6338 (in [0, 0.8]: fail); 10 times, the last at day 0 11:25
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6373 (>= 0.8: fail); day_type.p_trend_up = 0.0009 (>= 0.4: fail); intraday.vwap_dist_atr = 7.5669 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0244 (in [0.25, 0.6]: fail); 5 times, the last at day 0 14:50
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: day_type.p_trend_up = 0.0009 (>= 0.4: fail); intraday.vwap_dist_atr = 7.9982 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0192 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:55
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6719 (>= 0.8: fail); day_type.p_trend_up = 0.0008 (>= 0.4: fail); intraday.vwap_dist_atr = 6.664 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1923 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0027 (> 0: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6096 (>= 0.8: fail); day_type.p_trend_up = 0.0007 (>= 0.4: fail); intraday.vwap_dist_atr = 6.2093 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0012 (> 0: fail)
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 10 — failed: day_type.p_trend_up = 0.0008 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.8671 (>= -0.3: fail)
- day 0 14:55 — abstention `no_setup` of `range_break_long` on symbol 10 — failed: intraday.range_30m_atr = 2.0705 (<= 2: fail); day_type.p_trend_up = 0.0009 (>= 0.35: fail)
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.9017 (>= 1: fail); intraday.efficiency_30m = 0.2143 (>= 0.4: fail); day_type.p_trend_up = 0.001 (>= 0.5: fail); 3 times, the last at day 0 15:10
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: day_type.p_trend_up = 0.0012 (>= 0.5: fail)
- day 0 15:20 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.efficiency_30m = 0.3898 (>= 0.4: fail); day_type.p_trend_up = 0.0011 (>= 0.5: fail); 5 times, the last at day 0 15:40

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `day_type` = plunge_recover, `episode` = rally, `hod_min` = 385, `lod_min` = 25, `symbol` = 10 | `day_offset` = 0, `day_type` = plunge_recover, `episode` = rally, `hod_min` = 385, `lod_min` = 25, `symbol` = 10 | pass | the hidden label of symbol 10 that day is plunge_recover |
| day_type | `day_offset` = 0, `minute` = 30, `p.plunge_recover` = 0.9883, `symbol` = 10, `truth` = plunge_recover | `day_offset` = 0, `minute` = 30, `p.plunge_recover` = 0.9883, `symbol` = 10, `truth` = plunge_recover | pass | the posterior of plunge_recover at 10:00 against the truth label |
| day_type | `day_offset` = 0, `minute` = 120, `p.plunge_recover` = 0.9974, `symbol` = 10, `truth` = plunge_recover | `day_offset` = 0, `minute` = 120, `p.plunge_recover` = 0.9974, `symbol` = 10, `truth` = plunge_recover | pass | the posterior of plunge_recover at 11:30 against the truth label |
| day_type | `day_offset` = 0, `minute` = 330, `p.plunge_recover` = 0.9979, `symbol` = 10, `truth` = plunge_recover | `day_offset` = 0, `minute` = 330, `p.plunge_recover` = 0.9979, `symbol` = 10, `truth` = plunge_recover | pass | the posterior of plunge_recover at 15:00 against the truth label |

**Why:** The intraday day-type posterior is updated at each scan from the symbol's own path; the truth label is hidden from the kernel and only joined here for the comparison. The posterior need not agree with the label: the truth report scores how often it does.

<!-- case:market.day_type_plunge_recover end -->

<!-- case:market.day_type_range begin -->
### `market.day_type_range`

**A range day: the day-type posterior through the session against the truth label**

**Shows:** [docs/07-siddhi-inference.md#43-posterior](../07-siddhi-inference.md#43-posterior) · **Level:** run · **Case file:** `cases/market/day_type_range.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). The case follows symbol 3.

```bash
artha case run market.day_type_range    # the expectations, pass or fail, and the output hash
artha case run market.day_type_range --dump truth --symbol 3    # the rows behind them, as JSON lines
artha case run market.day_type_range --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `day_type` = range, `episode` = consolidation, `hod_min` = 0, `lod_min` = 118, `symbol` = 3 | `day_offset` = 0, `day_type` = range, `episode` = consolidation, `hod_min` = 0, `lod_min` = 118, `symbol` = 3 | pass | the hidden label of symbol 3 that day is range |
| day_type | `day_offset` = 0, `minute` = 30, `p.range` = 0.3387, `symbol` = 3, `truth` = range | `day_offset` = 0, `minute` = 30, `p.range` = 0.3387, `symbol` = 3, `truth` = range | pass | the posterior of range at 10:00 against the truth label |
| day_type | `day_offset` = 0, `minute` = 120, `p.range` = 0.4089, `symbol` = 3, `truth` = range | `day_offset` = 0, `minute` = 120, `p.range` = 0.4089, `symbol` = 3, `truth` = range | pass | the posterior of range at 11:30 against the truth label |
| day_type | `day_offset` = 0, `minute` = 330, `p.range` = 0.5646, `symbol` = 3, `truth` = range | `day_offset` = 0, `minute` = 330, `p.range` = 0.5646, `symbol` = 3, `truth` = range | pass | the posterior of range at 15:00 against the truth label |

**Why:** The intraday day-type posterior is updated at each scan from the symbol's own path; the truth label is hidden from the kernel and only joined here for the comparison. The posterior need not agree with the label: the truth report scores how often it does.

<!-- case:market.day_type_range end -->

<!-- case:market.day_type_spike_fade begin -->
### `market.day_type_spike_fade`

**A spike-fade day: the day-type posterior through the session against the truth label**

**Shows:** [docs/07-siddhi-inference.md#43-posterior](../07-siddhi-inference.md#43-posterior) · **Level:** run · **Case file:** `cases/market/day_type_spike_fade.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 2 session(s), the exercise preset and the default playbooks (dev seed). The case follows symbol 5 on session 2.

```bash
artha case run market.day_type_spike_fade    # the expectations, pass or fail, and the output hash
artha case run market.day_type_spike_fade --dump truth --symbol 5    # the rows behind them, as JSON lines
artha case run market.day_type_spike_fade --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0498 (>= 0.4: fail); intraday.vwap_dist_atr = 6.5559 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.046 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0006 (> 0: fail); 3 times, the last at day 1 10:40
- day 1 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0684 (>= 0.4: fail); intraday.vwap_dist_atr = 4.5066 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1839 (in [0.25, 0.6]: fail)
- day 1 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0432 (>= 0.4: fail); intraday.vwap_dist_atr = 3.4714 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0038 (> 0: fail); 8 times, the last at day 1 11:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 1, `day_type` = spike_fade, `episode` = neutral, `hod_min` = 49, `lod_min` = 317, `symbol` = 5 | `day_offset` = 1, `day_type` = spike_fade, `episode` = neutral, `hod_min` = 49, `lod_min` = 317, `symbol` = 5 | pass | the hidden label of symbol 5 that day is spike_fade |
| day_type | `day_offset` = 1, `minute` = 30, `p.spike_fade` = 0.9453, `symbol` = 5, `truth` = spike_fade | `day_offset` = 1, `minute` = 30, `p.spike_fade` = 0.9453, `symbol` = 5, `truth` = spike_fade | pass | the posterior of spike_fade at 10:00 against the truth label |
| day_type | `day_offset` = 1, `minute` = 120, `p.spike_fade` = 0.9668, `symbol` = 5, `truth` = spike_fade | `day_offset` = 1, `minute` = 120, `p.spike_fade` = 0.9668, `symbol` = 5, `truth` = spike_fade | pass | the posterior of spike_fade at 11:30 against the truth label |
| day_type | `day_offset` = 1, `minute` = 330, `p.spike_fade` = 0.9926, `symbol` = 5, `truth` = spike_fade | `day_offset` = 1, `minute` = 330, `p.spike_fade` = 0.9926, `symbol` = 5, `truth` = spike_fade | pass | the posterior of spike_fade at 15:00 against the truth label |

**Why:** The intraday day-type posterior is updated at each scan from the symbol's own path; the truth label is hidden from the kernel and only joined here for the comparison. The posterior need not agree with the label: the truth report scores how often it does.

<!-- case:market.day_type_spike_fade end -->

<!-- case:market.day_type_trend_down begin -->
### `market.day_type_trend_down`

**A trend-down day: the day-type posterior through the session against the truth label**

**Shows:** [docs/07-siddhi-inference.md#43-posterior](../07-siddhi-inference.md#43-posterior) · **Level:** run · **Case file:** `cases/market/day_type_trend_down.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). The case follows symbol 9.

```bash
artha case run market.day_type_trend_down    # the expectations, pass or fail, and the output hash
artha case run market.day_type_trend_down --dump truth --symbol 9    # the rows behind them, as JSON lines
artha case run market.day_type_trend_down --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `day_type` = trend_down, `episode` = neutral, `hod_min` = 29, `lod_min` = 327, `symbol` = 9 | `day_offset` = 0, `day_type` = trend_down, `episode` = neutral, `hod_min` = 29, `lod_min` = 327, `symbol` = 9 | pass | the hidden label of symbol 9 that day is trend_down |
| day_type | `day_offset` = 0, `minute` = 30, `p.trend_down` = 0.0597, `symbol` = 9, `truth` = trend_down | `day_offset` = 0, `minute` = 30, `p.trend_down` = 0.0597, `symbol` = 9, `truth` = trend_down | pass | the posterior of trend_down at 10:00 against the truth label |
| day_type | `day_offset` = 0, `minute` = 120, `p.trend_down` = 0.4418, `symbol` = 9, `truth` = trend_down | `day_offset` = 0, `minute` = 120, `p.trend_down` = 0.4418, `symbol` = 9, `truth` = trend_down | pass | the posterior of trend_down at 11:30 against the truth label |
| day_type | `day_offset` = 0, `minute` = 330, `p.trend_down` = 0.584, `symbol` = 9, `truth` = trend_down | `day_offset` = 0, `minute` = 330, `p.trend_down` = 0.584, `symbol` = 9, `truth` = trend_down | pass | the posterior of trend_down at 15:00 against the truth label |

**Why:** The intraday day-type posterior is updated at each scan from the symbol's own path; the truth label is hidden from the kernel and only joined here for the comparison. The posterior need not agree with the label: the truth report scores how often it does.

<!-- case:market.day_type_trend_down end -->

<!-- case:market.day_type_trend_up begin -->
### `market.day_type_trend_up`

**A trend-up day: the day-type posterior through the session against the truth label**

**Shows:** [docs/07-siddhi-inference.md#43-posterior](../07-siddhi-inference.md#43-posterior) · **Level:** run · **Case file:** `cases/market/day_type_trend_up.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). The case follows symbol 6.

```bash
artha case run market.day_type_trend_up    # the expectations, pass or fail, and the output hash
artha case run market.day_type_trend_up --dump truth --symbol 6    # the rows behind them, as JSON lines
artha case run market.day_type_trend_up --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `day_type` = trend_up, `episode` = rally, `hod_min` = 230, `lod_min` = 55, `symbol` = 6 | `day_offset` = 0, `day_type` = trend_up, `episode` = rally, `hod_min` = 230, `lod_min` = 55, `symbol` = 6 | pass | the hidden label of symbol 6 that day is trend_up |
| day_type | `day_offset` = 0, `minute` = 30, `p.trend_up` = 0.2491, `symbol` = 6, `truth` = trend_up | `day_offset` = 0, `minute` = 30, `p.trend_up` = 0.2491, `symbol` = 6, `truth` = trend_up | pass | the posterior of trend_up at 10:00 against the truth label |
| day_type | `day_offset` = 0, `minute` = 120, `p.trend_up` = 0.193, `symbol` = 6, `truth` = trend_up | `day_offset` = 0, `minute` = 120, `p.trend_up` = 0.193, `symbol` = 6, `truth` = trend_up | pass | the posterior of trend_up at 11:30 against the truth label |
| day_type | `day_offset` = 0, `minute` = 330, `p.trend_up` = 0.2149, `symbol` = 6, `truth` = trend_up | `day_offset` = 0, `minute` = 330, `p.trend_up` = 0.2149, `symbol` = 6, `truth` = trend_up | pass | the posterior of trend_up at 15:00 against the truth label |

**Why:** The intraday day-type posterior is updated at each scan from the symbol's own path; the truth label is hidden from the kernel and only joined here for the comparison. The posterior need not agree with the label: the truth report scores how often it does.

<!-- case:market.day_type_trend_up end -->

<!-- case:market.early_close begin -->
### `market.early_close`

**An early-close session: the session ends at 13:00, flat_by and the buckets move with it**

**Shows:** [docs/08-strategies-and-plans.md#2-time-buckets](../08-strategies-and-plans.md#2-time-buckets) · **Level:** run · **Case file:** `cases/market/early_close.toml`

**Setup:** Friday 2025-11-28, a 13:00 early close in the built-in calendar. Symbol 3 is flat at $50.00; 100 shares are bought at 10:00 and held.

![Scripted path of market.early_close: price against minute of session, fills in red](../assets/cases/market.early_close.svg)

```bash
artha case run market.early_close    # the expectations, pass or fail, and the output hash
artha case run market.early_close --dump bucket    # the rows behind them, as JSON lines
artha case run market.early_close --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 29033
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 12:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 12:50 — order 3 (exit) sell market × 100: new → filled
- day 0 12:51 — fill of order 3 (exit): sell × 100 at 50 (reference 50, slippage 0 bp, fees 0.1556); its bar 12:50–12:51: open 50, high 50, low 50, close 50, volume 36990
- day 0 12:51 — ledger `sell`: unsettled 4999.8444, settles on 2025-12-01; balances after: settled 95000, unsettled 4999.8444, reserved 0
- day 0 12:51 — trade closed by session_end: 100 shares, entry 50, exit 50, net -0.1556, R -0.0016

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 50.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 5001 | 30000 | pass |
| 20 | `gross_exposure` | 5001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 101 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 64987 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -170 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| bucket | `from` = midday, `minute` = 150, `to` = power_hour | `from` = midday, `minute` = 150, `to` = power_hour | pass | the power hour bucket is the last hour, from 12:00 |
| trade | `exit` = session_end, `minute` = 201, `symbol` = 3 | `exit` = session_end, `minute` = 201, `symbol` = 3 | pass | the position is closed at flat_by, 12:50, ten minutes before the 13:00 close |
| bucket | `from` = power_hour, `minute` = 210, `to` = overnight | `from` = power_hour, `minute` = 210, `to` = overnight | pass | the last bucket change of the day |

**Why:** On an early close the regular session is 210 minutes; buckets ending after the close are cut at 10 minutes before it, PowerHour becomes the last hour and flat_by moves with the close (docs/08 §2 rule 6).

<!-- case:market.early_close end -->

<!-- case:market.pump begin -->
### `market.pump`

**The pump_classic pattern: quiet sessions, then rallies on promotions; the pump score rises with it**

**Shows:** [docs/05-mock-market.md#9-determinism-addressing-and-the-provider](../05-mock-market.md#9-determinism-addressing-and-the-provider) · **Level:** run · **Case file:** `cases/market/pump.toml`

**Setup:** Seed 7, a 15-symbol universe (symbol 5 is a nano cap), nine sessions, no playbooks. Symbol 5 runs the pump_classic script. A manual buy of 10 shares is sent at 10:30 on offsets 4, 6, 7 and 8 only to read the pump score from the gate; min_price, max_spread_bps, restricted_catalysts and pump_block are relaxed so that they are approved.

```bash
artha case run market.pump    # the expectations, pass or fail, and the output hash
artha case run market.pump --dump truth --symbol 5    # the rows behind them, as JSON lines
artha case run market.pump --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 4 10:30 — risk decision 1 on a manual subject: rejected by `price_below_min` (value 0.3426, limit 0.5), `invalid_stop` (value -1574, limit 3)
- day 6 10:30 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 6 10:30 — order 1 (entry) buy market × 10: new → filled
- day 6 10:30 — order 2 (stop_loss) sell stop at 0.5 × 10: held → new → cancelled (exit: SessionEnd)
- day 6 10:30 — ledger `reserve`: reserved 6.1516; balances after: settled 100000, unsettled 0, reserved 6.1516
- day 6 10:32 — fill of order 1 (entry): buy × 10 at 0.612 (reference 0.6083, slippage 59.9984 bp, fees 0); its bar 10:31–10:32: open 0.6112, high 0.612, low 0.6111, close 0.6111, volume 4003
- day 6 10:32 — ledger `release`: reserved -6.1516; balances after: settled 100000, unsettled 0, reserved 0
- day 6 10:32 — ledger `buy`: settled -6.12; balances after: settled 99993.88, unsettled 0, reserved 0
- day 6 15:50 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 6 15:50 — order 3 (exit) sell market × 10: new → filled
- day 6 15:51 — fill of order 3 (exit): sell × 10 at 0.6908 (reference 0.695, slippage 60.4317 bp, fees 0.0019); its bar 15:50–15:51: open 0.6908, high 0.6921, low 0.6908, close 0.6916, volume 36974
- day 6 15:51 — ledger `sell`: unsettled 6.9061, settles on 2025-01-14; balances after: settled 99993.88, unsettled 6.9061, reserved 0
- day 6 15:51 — trade closed by session_end: 10 shares, entry 0.612, exit 0.6908, net 0.7861, R 0.7019
- day 7 07:00 — ledger `settle`: settled 6.9061, unsettled -6.9061, settles on 2025-01-14; balances after: settled 100000.7861, unsettled 0, reserved 0
- day 7 10:30 — risk decision 4 on a manual subject: approved, all 27 checks passed
- day 7 10:30 — order 4 (entry) buy market × 10: new → filled
- day 7 10:30 — order 5 (stop_loss) sell stop at 0.5 × 10: held → new → cancelled (exit: SessionEnd)
- day 7 10:30 — ledger `reserve`: reserved 10.7535; balances after: settled 100000.7861, unsettled 0, reserved 10.7535
- day 7 10:33 — fill of order 4 (entry): buy × 10 at 1.07 (reference 1.0587, slippage 107.212 bp, fees 0); its bar 10:32–10:33: open 1.0639, high 1.0692, low 1.0639, close 1.0692, volume 19325
- day 7 10:33 — ledger `release`: reserved -10.7535; balances after: settled 100000.7861, unsettled 0, reserved 0
- day 7 10:33 — ledger `buy`: settled -10.7; balances after: settled 99990.0861, unsettled 0, reserved 0
- day 7 15:50 — risk decision 5 on a exit subject: approved, all 4 checks passed
- day 7 15:50 — order 6 (exit) sell market × 10: new → filled
- day 7 15:52 — fill of order 6 (exit): sell × 10 at 1.31 (reference 1.3105, slippage 3.8153 bp, fees 0.002); its bar 15:51–15:52: open 1.3132, high 1.3133, low 1.3114, close 1.3133, volume 56290
- day 7 15:52 — ledger `sell`: unsettled 13.098, settles on 2025-01-15; balances after: settled 99990.0861, unsettled 13.098, reserved 0
- day 7 15:52 — trade closed by session_end: 10 shares, entry 1.07, exit 1.31, net 2.398, R 0.4207
- day 8 07:00 — ledger `settle`: settled 13.098, unsettled -13.098, settles on 2025-01-15; balances after: settled 100003.1841, unsettled 0, reserved 0
- day 8 10:30 — risk decision 6 on a manual subject: approved, all 27 checks passed
- day 8 10:30 — order 7 (entry) buy market × 10: new → filled
- day 8 10:30 — order 8 (stop_loss) sell stop at 0.5 × 10: held → new → cancelled (exit: SessionEnd)
- day 8 10:30 — ledger `reserve`: reserved 19.5975; balances after: settled 100003.1841, unsettled 0, reserved 19.5975
- day 8 10:32 — fill of order 7 (entry): buy × 10 at 1.94 (reference 1.9407, slippage -3.6069 bp, fees 0); its bar 10:31–10:32: open 1.9393, high 1.9393, low 1.9294, close 1.9356, volume 33477
- day 8 10:32 — ledger `release`: reserved -19.5975; balances after: settled 100003.1841, unsettled 0, reserved 0
- day 8 10:32 — ledger `buy`: settled -19.4; balances after: settled 99983.7841, unsettled 0, reserved 0
- day 8 15:50 — risk decision 7 on a exit subject: approved, all 4 checks passed
- day 8 15:50 — order 9 (exit) sell market × 10: new → filled
- day 8 15:51 — fill of order 9 (exit): sell × 10 at 2.35 (reference 2.3561, slippage 26.1019 bp, fees 0.0023); its bar 15:50–15:51: open 2.3553, high 2.3745, low 2.3553, close 2.3745, volume 101781
- day 8 15:51 — ledger `sell`: unsettled 23.4977, settles on 2025-01-16; balances after: settled 99983.7841, unsettled 23.4977, reserved 0
- day 8 15:51 — trade closed by session_end: 10 shares, entry 1.94, exit 2.35, net 4.0977, R 0.2846

**Every check of risk decision 1** (rejected, day 4 10:30, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 0.3426 | 0.5 | **fail** |
| 11 | `pump_risk` | 0 | 100 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 10 | 0 | pass |
| 14 | `invalid_stop` | -1574 | 3 | **fail** |
| 15 | `insufficient_cash` | 3.4431 | 100000 | pass |
| 16 | `bucket_envelope` | 3.4431 | 13636.3636 | pass |
| 17 | `position_cap` | 3.426 | 10000 | pass |
| 18 | `symbol_concentration` | 3.426 | 10000 | pass |
| 19 | `sector_cap` | 3.426 | 30000 | pass |
| 20 | `gross_exposure` | 3.426 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 3.426 | 2000 | pass |
| 23 | `liquidity_cap` | 10 | 2375 | pass |
| 24 | `spread_wide` | 129.2597 | 1000 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -320 | 0 | pass |

**Every check of risk decision 2** (approved, day 6 10:30, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 0.6121 | 0.5 | pass |
| 11 | `pump_risk` | 47.6564 | 100 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 10 | 0 | pass |
| 14 | `invalid_stop` | 1121 | 3 | pass |
| 15 | `insufficient_cash` | 6.1516 | 100000 | pass |
| 16 | `bucket_envelope` | 6.1516 | 13636.3636 | pass |
| 17 | `position_cap` | 6.121 | 10000 | pass |
| 18 | `symbol_concentration` | 6.121 | 10000 | pass |
| 19 | `sector_cap` | 6.121 | 30000 | pass |
| 20 | `gross_exposure` | 6.121 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 1.121 | 2000 | pass |
| 23 | `liquidity_cap` | 10 | 2239 | pass |
| 24 | `spread_wide` | 123.2843 | 1000 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -320 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `catalyst` = {absent: true}, `day_offset` = 4, `episode` = consolidation, `episode_day` = 4, `gap` = -0.0161, `symbol` = 5 | `catalyst` = –, `day_offset` = 4, `episode` = consolidation, `episode_day` = 4, `gap` = -0.0161, `symbol` = 5 | pass | the truth of offset 4 |
| truth | `catalyst` = 2010100006, `day_offset` = 6, `episode` = rally, `episode_day` = 0, `gap` = 0.4957, `symbol` = 5 | `catalyst` = 2010100006, `day_offset` = 6, `episode` = rally, `episode_day` = 0, `gap` = 0.4957, `symbol` = 5 | pass | the truth of offset 6 |
| truth | `catalyst` = 2010200006, `day_offset` = 7, `episode` = rally, `episode_day` = 1, `gap` = 0.3802, `symbol` = 5 | `catalyst` = 2010200006, `day_offset` = 7, `episode` = rally, `episode_day` = 1, `gap` = 0.3802, `symbol` = 5 | pass | the truth of offset 7 |
| truth | `catalyst` = 2010300006, `day_offset` = 8, `episode` = rally, `episode_day` = 2, `gap` = 0.2825, `symbol` = 5 | `catalyst` = 2010300006, `day_offset` = 8, `episode` = rally, `episode_day` = 2, `gap` = 0.2825, `symbol` = 5 | pass | the truth of offset 8 |
| decision | `check.pump_risk.value` = 0, `day_offset` = 4, `subject_kind` = manual | `check.pump_risk.value` = 0, `day_offset` = 4, `subject_kind` = manual | pass | the screener's pump score of symbol 5 at 10:30 on offset 4 |
| decision | `check.pump_risk.value` = 47.6564, `day_offset` = 6, `subject_kind` = manual | `check.pump_risk.value` = 47.6564, `day_offset` = 6, `subject_kind` = manual | pass | the screener's pump score of symbol 5 at 10:30 on offset 6 |
| decision | `check.pump_risk.value` = 62.5325, `day_offset` = 7, `subject_kind` = manual | `check.pump_risk.value` = 62.5325, `day_offset` = 7, `subject_kind` = manual | pass | the screener's pump score of symbol 5 at 10:30 on offset 7 |
| decision | `check.pump_risk.value` = 60.6101, `day_offset` = 8, `subject_kind` = manual | `check.pump_risk.value` = 60.6101, `day_offset` = 8, `subject_kind` = manual | pass | the screener's pump score of symbol 5 at 10:30 on offset 8 |

**Why:** pump_classic gives the symbol quiet sessions and then a rally episode with a promotion catalyst each day; the screener's pump score, read by the gate's PumpRisk check, climbs through the rally. The catalysts are the truth's catalyst field (a promotion is a restricted kind by default, risk.event_restricted).

<!-- case:market.pump end -->

<!-- case:market.regime_bear begin -->
### `market.regime_bear`

**A bear regime day: the regime posterior against the truth label**

**Shows:** [docs/07-siddhi-inference.md#3-market-regime](../07-siddhi-inference.md#3-market-regime) · **Level:** run · **Case file:** `cases/market/regime_bear.toml`

**Setup:** A natural run: seed 6, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed).

```bash
artha case run market.regime_bear    # the expectations, pass or fail, and the output hash
artha case run market.regime_bear --dump truth --symbol 1    # the rows behind them, as JSON lines
artha case run market.regime_bear --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `regime` = bear, `symbol` = 1 | `day_offset` = 0, `regime` = bear, `symbol` = 1 | pass | the hidden regime of the session is bear |
| regime | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.6078, bull: 0.0639, chop: 0.1716, stress: 0.1567}, `state` = bear, `truth` = bear | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.6078, bull: 0.0639, chop: 0.1716, stress: 0.1567}, `state` = bear, `truth` = bear | pass | the regime posterior at 09:35 |
| regime | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.6293, bull: 0.0589, chop: 0.1715, stress: 0.1403}, `state` = bear, `truth` = bear | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.6293, bull: 0.0589, chop: 0.1715, stress: 0.1403}, `state` = bear, `truth` = bear | pass | and at 15:30 |

**Why:** The market regime model is fitted on the benchmark's history; the truth regime of the session is hidden from it. The posterior need not agree with the label (see evaluation.truth_report for how often it does).

<!-- case:market.regime_bear end -->

<!-- case:market.regime_bull begin -->
### `market.regime_bull`

**A bull regime day: the regime posterior against the truth label**

**Shows:** [docs/07-siddhi-inference.md#3-market-regime](../07-siddhi-inference.md#3-market-regime) · **Level:** run · **Case file:** `cases/market/regime_bull.toml`

**Setup:** A natural run: seed 3, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed).

```bash
artha case run market.regime_bull    # the expectations, pass or fail, and the output hash
artha case run market.regime_bull --dump truth --symbol 1    # the rows behind them, as JSON lines
artha case run market.regime_bull --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 4.7929 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0026 (> 0: fail); 6 times, the last at day 0 14:30
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.4361 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:45
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.2751 (<= 2: fail); intraday.last_vs_high_30m_atr = -2.0106 (>= -0.3: fail); 4 times, the last at day 0 14:50
- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.last_vs_high_30m_atr = -0.6648 (>= -0.3: fail); 2 times, the last at day 0 14:55
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.7815 (>= 0.8: fail); intraday.vwap_dist_atr = 2.0427 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0021 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.efficiency_30m = 0.1174 (>= 0.4: fail); intraday.range_pos = 0.6842 (>= 0.75: fail); day_type.p_trend_up = 0.492 (>= 0.5: fail); intraday.rvol_tod = 0.8486 (>= 1: fail); 3 times, the last at day 0 15:30
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.efficiency_30m = 0.3516 (>= 0.4: fail); intraday.rvol_tod = 0.8417 (>= 1: fail); 3 times, the last at day 0 15:40
- day 0 15:25 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.rvol_tod = 0.8338 (>= 1: fail)
- day 0 15:35 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.efficiency_30m = 0.1154 (>= 0.4: fail); intraday.range_pos = 0.7399 (>= 0.75: fail); intraday.rvol_tod = 0.8369 (>= 1: fail)

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `regime` = bull, `symbol` = 1 | `day_offset` = 0, `regime` = bull, `symbol` = 1 | pass | the hidden regime of the session is bull |
| regime | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.2446, bull: 0.4447, chop: 0.2962, stress: 0.0145}, `state` = bull, `truth` = bull | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.2446, bull: 0.4447, chop: 0.2962, stress: 0.0145}, `state` = bull, `truth` = bull | pass | the regime posterior at 09:35 |
| regime | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.2399, bull: 0.4412, chop: 0.3089, stress: 0.01}, `state` = bull, `truth` = bull | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.2399, bull: 0.4412, chop: 0.3089, stress: 0.01}, `state` = bull, `truth` = bull | pass | and at 15:30 |

**Why:** The market regime model is fitted on the benchmark's history; the truth regime of the session is hidden from it. The posterior need not agree with the label (see evaluation.truth_report for how often it does).

<!-- case:market.regime_bull end -->

<!-- case:market.regime_chop begin -->
### `market.regime_chop`

**A chop regime day: the regime posterior against the truth label**

**Shows:** [docs/07-siddhi-inference.md#3-market-regime](../07-siddhi-inference.md#3-market-regime) · **Level:** run · **Case file:** `cases/market/regime_chop.toml`

**Setup:** A natural run: seed 1, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed).

```bash
artha case run market.regime_chop    # the expectations, pass or fail, and the output hash
artha case run market.regime_chop --dump truth --symbol 1    # the rows behind them, as JSON lines
artha case run market.regime_chop --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `regime` = chop, `symbol` = 1 | `day_offset` = 0, `regime` = chop, `symbol` = 1 | pass | the hidden regime of the session is chop |
| regime | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.0168, bull: 0.942, chop: 0.0312, stress: 0.01}, `state` = bull, `truth` = chop | `day_offset` = 0, `minute` = 5, `p` = {bear: 0.0168, bull: 0.942, chop: 0.0312, stress: 0.01}, `state` = bull, `truth` = chop | pass | the regime posterior at 09:35 |
| regime | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.0114, bull: 0.9542, chop: 0.0243, stress: 0.01}, `state` = bull, `truth` = chop | `day_offset` = 0, `minute` = 360, `p` = {bear: 0.0114, bull: 0.9542, chop: 0.0243, stress: 0.01}, `state` = bull, `truth` = chop | pass | and at 15:30 |

**Why:** The market regime model is fitted on the benchmark's history; the truth regime of the session is hidden from it. The posterior need not agree with the label (see evaluation.truth_report for how often it does).

<!-- case:market.regime_chop end -->

