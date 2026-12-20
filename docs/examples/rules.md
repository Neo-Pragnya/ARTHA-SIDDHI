# Cases: the common rules

Between a playbook's setup and the allocator, the kernel applies the same rules to every proposal ([08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal)). Rows 1–4 need no plan (data, regime, one live plan per strategy and symbol, cool-down). Rows 5–6 check the plan's geometry. Row 7 is the edge, row 8 the cap per scan:

| Row | Rule | Default | When it fails |
|---|---|---|---|
| 4 | No new plan from the strategy on the symbol for a while after a stop-out | 30 min | skipped |
| 5 | `0.4·atr_5m ≤ r_per_share ≤ 3·atr_5m` and `r_per_share ≥ 3 × spread` | — | `no_setup`, naming `plan.r_atr` or `plan.r_spread` |
| 6 | `(target − entry) / r_per_share ≥ min_rr` | 1.2 | `no_setup`, naming `plan.reward_risk` |

The edge rule and the cap per scan are on the [abstain](abstain.md) page (`negative_edge`, `costs_exceed_edge`, `low_confidence`).

**Try it yourself:** `rules.reward_to_risk` with `strategies.min_rr = 1.0`. The setup at 12:35 on the second session, which failed with a reward-to-risk of 1.04, becomes plan 8. The risk gate then rejects it for zero quantity, as it rejected plan 7 at 12:15. Passing one rule only hands the plan to the next.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:rules.cooldown_after_stop begin -->
### `rules.cooldown_after_stop`

**After a stop-out, no new plan from that strategy on the symbol for cooldown_after_stop_min**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/rules/cooldown_after_stop.toml`

**Setup:** A natural run: seed 15, a 20-symbol universe, 1 session(s), the exercise preset with range_revert_long enabled (dev seed). The control run sets cooldown_after_stop_min to 0.

```bash
artha case run rules.cooldown_after_stop    # the expectations, pass or fail, and the output hash
artha case run rules.cooldown_after_stop --dump trade --symbol 13    # the rows behind them, as JSON lines
artha case run rules.cooldown_after_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — plan 1 `orb_long` (real): entry stop_limit 170.35, stop 169.86, target 171.03, R/share 0.39, P(target) 0.3484 (uncalibrated), E[R net, lo] -0.8682; final status closed
- day 0 09:50 — sizing of plan 1: qty 58 = the smallest of risk 497, cash 584, position cap 58, liquidity 114150, bucket 132 (Kelly scale 1); binding bound position_cap
- day 0 09:50 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:50 — order 1 (entry) buy stop_limit (stop 170.25, limit 170.29) × 58: new → filled
- day 0 09:50 — order 2 (stop_loss) sell stop at 169.86 × 0: held → new → cancelled (oco)
- day 0 09:50 — order 3 (take_profit) sell limit at 171.03 × 58: held → new → filled
- day 0 09:51 — fill of order 1 (entry): buy × 58 at 170.28 (reference 170.35, slippage -4.1092 bp, fees 0)
- day 0 09:51 — ledger `release`: reserved -9876.82; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:51 — ledger `buy`: settled -9876.24; balances after: settled 90123.76, unsettled 0, reserved 0
- day 0 09:55 — plan 2 `orb_long` (real): entry stop_limit 171.07, stop 169.86, target 171.03, R/share 0.39, P(target) 0.3782 (uncalibrated), E[R net, lo] -0.7702; final status closed
- day 0 09:55 — sizing of plan 2: qty 58 = the smallest of risk 498, cash 526, position cap 58, liquidity 114150, bucket 75 (Kelly scale 1); binding bound position_cap
- day 0 09:55 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 09:55 — order 4 (entry) buy stop_limit (stop 170.25, limit 170.3) × 58: new → filled
- day 0 09:55 — order 5 (stop_loss) sell stop at 169.86 × 58: held → new → filled
- day 0 09:55 — order 6 (take_profit) sell limit at 171.03 × 58: held → new → cancelled (oco: stop triggered)
- day 0 09:55 — fill of order 3 (take_profit): sell × 58 at 171.03 (reference 171.03, slippage 0 bp, fees 0.2854)
- day 0 09:55 — ledger `sell`: unsettled 9919.4546, settles on 2025-01-03; balances after: settled 90123.76, unsettled 9919.4546, reserved 0
- day 0 09:55 — trade closed by target: 58 shares, entry 170.28, exit 171.03, net 43.2146, R 1.9105
- day 0 10:00 — fill of order 4 (entry): buy × 58 at 170.3 (reference 171.07, slippage -45.0108 bp, fees 0)
- day 0 10:00 — ledger `release`: reserved -9877.4; balances after: settled 90123.76, unsettled 9919.4546, reserved 0
- day 0 10:00 — ledger `buy`: settled -9877.4; balances after: settled 80246.36, unsettled 9919.4546, reserved 0
- day 0 10:03 — fill of order 5 (stop_loss): sell × 58 at 169.83 (reference 169.86, slippage 1.7662 bp, fees 0.2835)
- day 0 10:03 — ledger `sell`: unsettled 9849.8565, settles on 2025-01-03; balances after: settled 80246.36, unsettled 19769.3111, reserved 0
- day 0 10:03 — trade closed by stop: 58 shares, entry 170.3, exit 169.83, net -27.5435, R -1.2177
- day 0 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.ret_open_sigma = 0.7104 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.5732 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:00
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.4194 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0203 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:15
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.4406 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0203 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.ret_open_sigma = 0.6671 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.623 (in [-0.3, 0.8]: fail)
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 13 — failed: intraday.range_30m_atr = 2.4485 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.9238 (>= -0.3: fail); 4 times, the last at day 0 14:40
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.vwap_dist_atr = 3.7947 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 5 times, the last at day 0 14:25
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.vwap_dist_atr = 4.2172 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2371 (in [0.25, 0.6]: fail)
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 13 — failed: intraday.vwap_dist_atr = 1.9613 (in [-0.3, 0.8]: fail); 4 times, the last at day 0 14:45
- day 0 14:45 — plan 5 `range_break_long` (real): entry stop_limit 173.82, stop 172.99, target 175.6, R/share 0.87, P(target) 0.2788 (uncalibrated), E[R net, lo] -0.437; final status closed
- day 0 14:45 — sizing of plan 5: qty 21 = the smallest of risk 256, cash 402, position cap 57, liquidity 84926, bucket 21 (Kelly scale 1); binding bound bucket
- day 0 14:45 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 14:45 — order 10 (entry) buy stop_limit (stop 173.86, limit 173.91) × 21: new → filled
- day 0 14:45 — order 11 (stop_loss) sell stop at 172.99 × 0: held → new → cancelled (oco)
- day 0 14:45 — order 12 (take_profit) sell limit at 175.6 × 21: held → new → filled
- day 0 14:46 — fill of order 10 (entry): buy × 21 at 173.88 (reference 173.815, slippage 3.7396 bp, fees 0)
- day 0 14:46 — ledger `release`: reserved -3652.11; balances after: settled 70333.68, unsettled 29597.3453, reserved 0
- … and 5 more steps of the same kind (`--dump` prints every row).

**Every check of risk decision 1** (approved, day 0 09:50, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 170.25 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 58 | 0 | pass |
| 14 | `invalid_stop` | 39 | 3 | pass |
| 15 | `insufficient_cash` | 9923.8725 | 100000 | pass |
| 16 | `bucket_envelope` | 9923.8725 | 22727.2727 | pass |
| 17 | `position_cap` | 9874.5 | 10000 | pass |
| 18 | `symbol_concentration` | 9874.5 | 10000 | pass |
| 19 | `sector_cap` | 9874.5 | 30000 | pass |
| 20 | `gross_exposure` | 9874.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 29.1536 | 2000 | pass |
| 23 | `liquidity_cap` | 58 | 114150 | pass |
| 24 | `spread_wide` | 2.3481 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| trade | `entry_minute` = 30, `exit` = stop, `minute` = 33, `r` = -1.2177, `strategy` = orb_long, `symbol` = 13 | `entry_minute` = 30, `exit` = stop, `minute` = 33, `r` = -1.2177, `strategy` = orb_long, `symbol` = 13 | pass | orb_long's trade on symbol 13 stops out at 10:03 |
| plan | `minute` = {max: 62, min: 33}, `shadow` = false, `strategy` = orb_long, `symbol` = 13, rows: 0 | `minute` = 20, `shadow` = false, `strategy` = orb_long, `symbol` = 13, rows: 0 | pass | no new orb_long plan on symbol 13 for 30 minutes (the cool-down is a Skip, so it leaves no row) |
| plan (control) | `entry_kind` = stop_limit, `id` = 3, `minute` = 40, `shadow` = false, `strategy` = orb_long, `symbol` = 13 | `entry_kind` = stop_limit, `id` = 3, `minute` = 40, `shadow` = false, `strategy` = orb_long, `symbol` = 13 | pass | with cooldown_after_stop_min = 0 a new plan is made at 10:10, seven minutes after the stop |

**Why:** Row 2 of the common rules skips a setup on a symbol where the same strategy was stopped out less than cooldown_after_stop_min (30) minutes ago.

**Try changing:** the control run is this case with `strategies.cooldown_after_stop_min` = 0, `strategies.range_revert_long.enabled` = true (its `[control]` table). The rows marked (control) above are its results; `artha case run rules.cooldown_after_stop --dump <kind> --control` prints its rows.

<!-- case:rules.cooldown_after_stop end -->

<!-- case:rules.reward_to_risk begin -->
### `rules.reward_to_risk`

**Reward to risk below min_rr**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/rules/reward_to_risk.toml`

**Setup:** A natural session: seed 4, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_revert_long on symbol 18 at 12:35 on session 2.

```bash
artha case run rules.reward_to_risk    # the expectations, pass or fail, and the output hash
artha case run rules.reward_to_risk --dump abstention --symbol 18    # the rows behind them, as JSON lines
artha case run rules.reward_to_risk --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 18 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.1276 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 2 times, the last at day 0 11:10
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.6154 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 5 times, the last at day 0 11:20
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_cross_count = 5 (<= 3: fail)
- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 18 — failed: intraday.range_30m_atr = 2.3078 (<= 2: fail); day_type.p_trend_up = 0.0357 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.8098 (>= -0.3: fail); 6 times, the last at day 1 14:55
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 18 — failed: intraday.range_30m_atr = 2.0806 (<= 2: fail); day_type.p_trend_up = 0.0387 (>= 0.35: fail); 2 times, the last at day 1 14:35
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.6391 (>= 0.8: fail); intraday.above_vwap_frac = 0.6127 (>= 0.7: fail); day_type.p_trend_up = 0.0387 (>= 0.4: fail); intraday.vwap_dist_atr = 7.3902 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0484 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:50
- day 0 14:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.7282 (>= 0.8: fail); intraday.above_vwap_frac = 0.6246 (>= 0.7: fail); day_type.p_trend_up = 0.0426 (>= 0.4: fail); intraday.vwap_dist_atr = 8.0494 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0694 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 1 11:30 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: intraday.adx_5m = 21.468 (< 18: fail); intraday.range_pos = 0.2903 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.5978 (>= 4: fail); 2 times, the last at day 1 11:50
- day 1 11:35 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: intraday.adx_5m = 21.0636 (< 18: fail); intraday.range_pos = 0.2366 (<= 0.2: fail)
- day 1 11:40 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: intraday.adx_5m = 21.2088 (< 18: fail); 3 times, the last at day 1 11:55
- day 1 12:15 — plan 7 `range_revert_long` (real): entry limit 48.83, stop 48.58, target 49.16, R/share 0.25, P(target) 0.4418 (uncalibrated), E[R net, lo] -0.6396; final status rejected
- day 1 12:15 — sizing of plan 7: qty 0 = the smallest of risk 785, cash 1654, position cap 204, liquidity 18266, bucket 2 (Kelly scale 1); binding bound min_notional
- day 1 12:15 — risk decision 7 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 1 12:20 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: intraday.range_pos = 0.2796 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.3983 (>= 4: fail); 3 times, the last at day 1 12:45
- day 1 12:25 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: intraday.range_pos = 0.2151 (<= 0.2: fail)
- day 1 12:35 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: plan.reward_risk = 1.037 (>= 1.2: fail)
- day 1 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.above_vwap_frac = 0.6556 (>= 0.7: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.3093 (>= 0.4: fail); intraday.vwap_dist_atr = 4.6268 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1493 (in [0.25, 0.6]: fail); 2 times, the last at day 1 14:30
- day 1 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.above_vwap_frac = 0.6618 (>= 0.7: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.2789 (>= 0.4: fail); intraday.vwap_dist_atr = 3.5868 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.003 (> 0: fail)
- day 1 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.7068 (>= 0.8: fail); intraday.above_vwap_frac = 0.6679 (>= 0.7: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.2558 (>= 0.4: fail); intraday.vwap_dist_atr = 2.8742 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0024 (> 0: fail)
- day 1 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.7736 (>= 0.8: fail); intraday.above_vwap_frac = 0.6737 (>= 0.7: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.2664 (>= 0.4: fail); intraday.vwap_dist_atr = 3.3717 (in [-0.3, 0.8]: fail); 2 times, the last at day 1 14:25
- day 1 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.above_vwap_frac = 0.6951 (>= 0.7: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.2772 (>= 0.4: fail); intraday.vwap_dist_atr = 3.9369 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.194 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 1 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: day_type.p_trend_up = 0.2596 (>= 0.4: fail); intraday.vwap_dist_atr = 3.3475 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0018 (> 0: fail); 2 times, the last at day 1 14:50
- day 1 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: day_type.p_trend_up = 0.2784 (>= 0.4: fail); intraday.vwap_dist_atr = 4.1144 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1642 (in [0.25, 0.6]: fail)
- day 1 14:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.6723 (>= 0.8: fail); day_type.p_trend_up = 0.2268 (>= 0.4: fail); intraday.vwap_dist_atr = 2.2185 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0034 (> 0: fail)
- day 1 15:05 — abstention `no_setup` of `power_hour_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.8474 (>= 1: fail); intraday.efficiency_30m = 0.045 (>= 0.4: fail); day_type.p_trend_up = 0.2533 (>= 0.5: fail); 2 times, the last at day 1 15:10

**Every check of risk decision 7** (rejected, day 1 12:15, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0008 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 48.83 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 25 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 81170.6079 | pass |
| 16 | `bucket_envelope` | 8977.91 | 9092.3962 | pass |
| 17 | `position_cap` | 0 | 10001.6358 | pass |
| 18 | `symbol_concentration` | 0 | 10009.3019 | pass |
| 19 | `sector_cap` | 0 | 30027.9056 | pass |
| 20 | `gross_exposure` | 0 | 70065.1131 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2001.8604 | pass |
| 23 | `liquidity_cap` | 0 | 32396 | pass |
| 24 | `spread_wide` | 6.1431 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -205 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 1, `evidence.plan.reward_risk.missing` = false, `evidence.plan.reward_risk.norm` = {absent: true}, `evidence.plan.reward_risk.note` = >= 1.2: fail, `evidence.plan.reward_risk.value` = 1.037, `evidence.plan.reward_risk.weight` = 0, `failed` = [plan.reward_risk], `minute` = 185, `strategy` = range_revert_long, `symbol` = 18 | `code` = no_setup, `day_offset` = 1, `evidence.plan.reward_risk.missing` = false, `evidence.plan.reward_risk.norm` = –, `evidence.plan.reward_risk.note` = >= 1.2: fail, `evidence.plan.reward_risk.value` = 1.037, `evidence.plan.reward_risk.weight` = 0, `failed` = [plan.reward_risk], `minute` = 185, `strategy` = range_revert_long, `symbol` = 18 | pass | (target - entry) / r_per_share must be at least min_rr = 1.2; plan.reward_risk fails. |

**Why:** (target - entry) / r_per_share must be at least min_rr = 1.2; plan.reward_risk fails.

<!-- case:rules.reward_to_risk end -->

<!-- case:rules.stop_too_large begin -->
### `rules.stop_too_large`

**Stop distance outside 0.4-3 ATR**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/rules/stop_too_large.toml`

**Setup:** A natural session: seed 28, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows plunge_reclaim_long on symbol 10 at 11:00.

```bash
artha case run rules.stop_too_large    # the expectations, pass or fail, and the output hash
artha case run rules.stop_too_large --dump abstention --symbol 10    # the rows behind them, as JSON lines
artha case run rules.stop_too_large --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 0.8633 (in [0, 0.8]: fail); 2 times, the last at day 0 10:35
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.vwap_dist_atr = 1.3717 (in [0, 0.8]: fail); 5 times, the last at day 0 11:05
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: plan.r_atr = 4.5235 (in [0.4, 3]: fail)
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.vwap_dist_atr = -0.3846 (in [0, 0.8]: fail); intraday.vwap_cross_count = 5 (<= 3: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.vwap_cross_count = 8 (<= 3: fail); 2 times, the last at day 0 11:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.plan.r_atr.missing` = false, `evidence.plan.r_atr.norm` = {absent: true}, `evidence.plan.r_atr.note` = in [0.4, 3]: fail, `evidence.plan.r_atr.value` = 4.5235, `evidence.plan.r_atr.weight` = 0, `failed` = [plan.r_atr], `minute` = 90, `strategy` = plunge_reclaim_long, `symbol` = 10 | `code` = no_setup, `day_offset` = 0, `evidence.plan.r_atr.missing` = false, `evidence.plan.r_atr.norm` = –, `evidence.plan.r_atr.note` = in [0.4, 3]: fail, `evidence.plan.r_atr.value` = 4.5235, `evidence.plan.r_atr.weight` = 0, `failed` = [plan.r_atr], `minute` = 90, `strategy` = plunge_reclaim_long, `symbol` = 10 | pass | The stop-distance rule requires 0.4 x atr_5m <= r_per_share <= 3 x atr_5m; plan.r_atr fails. |

**Why:** The stop-distance rule requires 0.4 x atr_5m <= r_per_share <= 3 x atr_5m; plan.r_atr fails.

<!-- case:rules.stop_too_large end -->

<!-- case:rules.stop_too_small begin -->
### `rules.stop_too_small`

**Stop distance too small against the spread: r_per_share < 3 x spread**

**Shows:** [docs/08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) · **Level:** run · **Case file:** `cases/rules/stop_too_small.toml`

**Setup:** A natural session: seed 31, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 5 at 10:00.

```bash
artha case run rules.stop_too_small    # the expectations, pass or fail, and the output hash
artha case run rules.stop_too_small --dump abstention --symbol 5    # the rows behind them, as JSON lines
artha case run rules.stop_too_small --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.3992 (>= 1.5: fail)
- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 5 — failed: plan.r_spread = 2.5 (>= 3: fail); 3 times, the last at day 0 10:15

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.plan.r_spread.missing` = false, `evidence.plan.r_spread.norm` = {absent: true}, `evidence.plan.r_spread.note` = >= 3: fail, `evidence.plan.r_spread.value` = 2.5, `evidence.plan.r_spread.weight` = 0, `failed` = [plan.r_spread], `minute` = 30, `strategy` = orb_long, `symbol` = 5 | `code` = no_setup, `day_offset` = 0, `evidence.plan.r_spread.missing` = false, `evidence.plan.r_spread.norm` = –, `evidence.plan.r_spread.note` = >= 3: fail, `evidence.plan.r_spread.value` = 2.5, `evidence.plan.r_spread.weight` = 0, `failed` = [plan.r_spread], `minute` = 30, `strategy` = orb_long, `symbol` = 5 | pass | The stop-distance rule requires r_per_share >= 3 x the spread; here it is not, so the setup abstains with NoSetup and plan.r_spread fails. |

**Why:** The stop-distance rule requires r_per_share >= 3 x the spread; here it is not, so the setup abstains with NoSetup and plan.r_spread fails.

<!-- case:rules.stop_too_small end -->

