# Cases: allocation across plans

Sizing one plan gives its own bounds ([sizing](sizing.md)). Allocation decides what happens when a scan proposes several plans at once ([09 §4.2](../09-portfolio-and-risk.md#42-allocation-across-plans)):

1. Plans are ordered by `utility = exp_r_net_lo`, best first (ties by plan id).
2. Each plan is sized against the portfolio *as it would be after the plans already funded in this pass*. Cash, the bucket envelope, open risk and position slots are consumed as the allocator walks the list.
3. Once `max_open_positions` or `max_open_risk` would be exceeded, the remaining plans get `qty = 0` with the bound that stopped them (`slots`, `risk`).
4. Plans already approved or working are never resized by a later pass. This is the hysteresis.

The cases show each of these: two plans sharing a bucket (`two_plans_one_bucket`), cash used up by the first plan (`cash_consumed`), the slot and open-risk limits, and a later pass that leaves a working plan alone (`hysteresis`).

**Try it yourself:**

- `allocation.max_open_positions` with `policy.max_open_positions = 8` (the default; the case lowers it). The plans that got `qty 0` with binding `slots` are funded (109 and 220 shares, binding `position_cap`). A later plan then gets 9 shares with binding `bucket`, because the envelope is nearly used.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:allocation.cash_consumed begin -->
### `allocation.cash_consumed`

**The first plan funded in a pass consumes cash that the second plan then lacks**

**Shows:** [docs/09-portfolio-and-risk.md#42-allocation-across-plans](../09-portfolio-and-risk.md#42-allocation-across-plans) · **Level:** run · **Case file:** `cases/allocation/cash_consumed.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, one session, burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). At 14:35 one scan proposes two range_break_long plans, on symbols 12 and 17. A manual position of 400 shares of symbol 1 (scripted flat at $50.00, bought at 10:00) uses $20,000 of cash; the position, symbol, sector and afternoon-bucket limits are widened so that cash and risk are what bind.

![Scripted path of allocation.cash_consumed: price against minute of session, fills in red](../assets/cases/allocation.cash_consumed.svg)

```bash
artha case run allocation.cash_consumed    # the expectations, pass or fail, and the output hash
artha case run allocation.cash_consumed --dump allocation --symbol 12    # the rows behind them, as JSON lines
artha case run allocation.cash_consumed --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 400: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49.5 × 400: held → new → cancelled (exit: SessionEnd)
- day 0 10:01 — fill of order 1 (entry): buy × 400 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4186
- day 0 10:01 — ledger `release`: reserved -20104.02; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -20000; balances after: settled 80000, unsettled 0, reserved 0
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
- day 0 14:35 — plan 5 `range_break_long` (real): entry stop_limit 369.48, stop 367.95, target 373.08, R/share 1.71, P(target) 0.3062 (uncalibrated), E[R net, lo] -0.32; final status closed
- day 0 14:35 — plan 6 `range_break_long` (real): entry stop_limit 30.99, stop 30.88, target 31.24, R/share 0.12, P(target) 0.2891 (uncalibrated), E[R net, lo] -0.8759; final status rejected
- day 0 14:35 — sizing of plan 5: qty 130 = the smallest of risk 130, cash 215, position cap 270, liquidity 16504, bucket 2447 (Kelly scale 1); binding bound risk
- day 0 14:35 — sizing of plan 6: qty 1017 = the smallest of risk 1408, cash 1017, position cap 3225, liquidity 7711, bucket 27629 (Kelly scale 1); binding bound cash
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7541 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1959 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2453 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:45
- day 0 14:35 — risk decision 6 on a plan subject: approved, all 27 checks passed
- day 0 14:35 — risk decision 7 on a plan subject: rejected by `gross_exposure` (value 99594.5, limit 70000)
- day 0 14:35 — order 6 (entry) buy stop_limit (stop 369.66, limit 369.75) × 130: new → filled
- day 0 14:35 — order 7 (stop_loss) sell stop at 367.95 × 0: held → new → cancelled (oco)
- day 0 14:35 — order 8 (take_profit) sell limit at 373.08 × 130: held → new → filled
- day 0 14:36 — fill of order 6 (entry): buy × 130 at 369.71 (reference 369.48, slippage 6.225 bp, fees 0)
- day 0 14:36 — ledger `release`: reserved -48067.5; balances after: settled 80000, unsettled 0, reserved 0
- day 0 14:36 — ledger `buy`: settled -48062.3; balances after: settled 31937.7, unsettled 0, reserved 0
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.0834 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.3472 (>= -0.3: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.9024 (>= 1: fail); intraday.efficiency_30m = 0.2632 (>= 0.4: fail); day_type.p_trend_up = 0.4559 (>= 0.5: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.2698 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:10 — plan 10 `power_hour_long` (real): entry limit 31.24, stop 31.14, target 31.41, R/share 0.11, P(target) 0.3792 (uncalibrated), E[R net, lo] -0.8251; final status rejected
- day 0 15:10 — sizing of plan 10: qty 0 = the smallest of risk 1503, cash 728, position cap 3200, liquidity 7612, bucket 1 (Kelly scale 1); binding bound min_notional
- day 0 15:10 — risk decision 11 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:11 — fill of order 8 (take_profit): sell × 130 at 373.08 (reference 373.08, slippage 0 bp, fees 1.3699)
- day 0 15:11 — ledger `sell`: unsettled 48499.0301, settles on 2025-01-03; balances after: settled 31937.7, unsettled 48499.0301, reserved 0
- day 0 15:11 — trade closed by target: 130 shares, entry 369.71, exit 373.08, net 436.7301, R 1.9646
- … and 10 more steps of the same kind (`--dump` prints every row).

**Every check of risk decision 7** (rejected, day 0 14:35, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 31 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 1017 | 0 | pass |
| 14 | `invalid_stop` | 12 | 3 | pass |
| 15 | `insufficient_cash` | 31684.635 | 31932.5 | pass |
| 16 | `bucket_envelope` | 79752.135 | 909090.9091 | pass |
| 17 | `position_cap` | 31527 | 100000 | pass |
| 18 | `symbol_concentration` | 31527 | 100000 | pass |
| 19 | `sector_cap` | 31527 | 100000 | pass |
| 20 | `gross_exposure` | 99594.5 | 70000 | **fail** |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 629.8965 | 2000 | pass |
| 23 | `liquidity_cap` | 1017 | 15047 | pass |
| 24 | `spread_wide` | 6.4537 | 25 | pass |
| 25 | `order_rate` | 1 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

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
| 13 | `zero_quantity` | 400 | 0 | pass |
| 14 | `invalid_stop` | 51 | 3 | pass |
| 15 | `insufficient_cash` | 20104.02 | 100000 | pass |
| 16 | `bucket_envelope` | 20104.02 | 22727.2727 | pass |
| 17 | `position_cap` | 20004 | 100000 | pass |
| 18 | `symbol_concentration` | 20004 | 100000 | pass |
| 19 | `sector_cap` | 20004 | 100000 | pass |
| 20 | `gross_exposure` | 20004 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 204 | 2000 | pass |
| 23 | `liquidity_cap` | 400 | 20157 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = risk, `minute` = 305, `notional` = 48055.8, `qty` = 130, `qty_by_bucket` = 2447, `qty_by_cash` = 215, `qty_by_risk` = 130, `rank` = 1, `risk` = 249.3811, `symbol` = 12, `utility` = -0.32 | `binding` = risk, `minute` = 305, `notional` = 48055.8, `qty` = 130, `qty_by_bucket` = 2447, `qty_by_cash` = 215, `qty_by_risk` = 130, `rank` = 1, `risk` = 249.3811, `symbol` = 12, `utility` = -0.32 | pass | the first plan is funded (risk binds); its notional is taken from the cash available to the rest of the pass |
| allocation | `binding` = cash, `minute` = 305, `notional` = 31527, `qty` = 1017, `qty_by_bucket` = 27629, `qty_by_cash` = 1017, `qty_by_risk` = 1408, `rank` = 2, `risk` = 180.5155, `symbol` = 17, `utility` = -0.8759 | `binding` = cash, `minute` = 305, `notional` = 31527, `qty` = 1017, `qty_by_bucket` = 27629, `qty_by_cash` = 1017, `qty_by_risk` = 1408, `rank` = 2, `risk` = 180.5155, `symbol` = 17, `utility` = -0.8759 | pass | the second plan's cash bound is what the first plan left: cash binds |

**Why:** qty_by_cash of the second plan = (available - the first plan's reservation) / (E x 1.005).

<!-- case:allocation.cash_consumed end -->

<!-- case:allocation.hysteresis begin -->
### `allocation.hysteresis`

**A later pass leaves an approved, working plan alone**

**Shows:** [docs/09-portfolio-and-risk.md#42-allocation-across-plans](../09-portfolio-and-risk.md#42-allocation-across-plans) · **Level:** run · **Case file:** `cases/allocation/hysteresis.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.46 (found by a search over dev-seed paths): the path of playbook.range_break_expired.

![Scripted path of allocation.hysteresis: price against minute of session, fills in red](../assets/cases/allocation.hysteresis.svg)

```bash
artha case run allocation.hysteresis    # the expectations, pass or fail, and the output hash
artha case run allocation.hysteresis --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run allocation.hysteresis --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.9897 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.22, stop 51.13, target 51.43, R/share 0.1, P(target) 0.4392 (uncalibrated), E[R net, lo] -0.893; final status expired
- day 0 14:20 — sizing of plan 1: qty 195 = the smallest of risk 1544, cash 1942, position cap 195, liquidity 10604, bucket 264 (Kelly scale 1); binding bound position_cap
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy stop_limit (stop 51.23, limit 51.24) × 195: new → expired (plan expiry)
- day 0 14:20 — order 2 (stop_loss) sell stop at 51.13 × 195: held → cancelled (parent expired)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.43 × 195: held → cancelled (parent expired)
- day 0 14:20 — ledger `reserve`: reserved 9991.8; balances after: settled 100000, unsettled 0, reserved 9991.8
- day 0 14:40 — ledger `release`: reserved -9991.8; balances after: settled 100000, unsettled 0, reserved 0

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
| 10 | `price_below_min` | 51.23 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 195 | 0 | pass |
| 14 | `invalid_stop` | 10 | 3 | pass |
| 15 | `insufficient_cash` | 10039.7993 | 100000 | pass |
| 16 | `bucket_envelope` | 10039.7993 | 13636.3636 | pass |
| 17 | `position_cap` | 9989.85 | 10000 | pass |
| 18 | `symbol_concentration` | 9989.85 | 10000 | pass |
| 19 | `sector_cap` | 9989.85 | 30000 | pass |
| 20 | `gross_exposure` | 9989.85 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 31.5707 | 2000 | pass |
| 23 | `liquidity_cap` | 195 | 49902 | pass |
| 24 | `spread_wide` | 5.8565 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = position_cap, `minute` = 290, `qty` = 195, `symbol` = 3, rows: 1 | `binding` = position_cap, `minute` = 290, `qty` = 195, `symbol` = 3, rows: 1 | pass | the plan is sized once, at the scan that proposed it (14:20) |
| plan | `expiry` = 2025-01-02T19:40:00.000Z, `minute` = 290, `statuses` = [proposed, sized, approved, working, expired], `strategy` = range_break_long, `symbol` = 3 | `expiry` = 2025-01-02T19:40:00.000Z, `minute` = 290, `statuses` = [proposed, sized, approved, working, expired], `strategy` = range_break_long, `symbol` = 3 | pass | it is approved and works through the scans of 14:25, 14:30 and 14:35 without being resized, until it expires |

**Why:** Plans already Approved or Working are not resized or cancelled by a later pass; they end by fill, expiry or cancellation.

<!-- case:allocation.hysteresis end -->

<!-- case:allocation.max_open_positions begin -->
### `allocation.max_open_positions`

**With no position slot left, the plans of a scan get zero quantity with binding Slots**

**Shows:** [docs/09-portfolio-and-risk.md#42-allocation-across-plans](../09-portfolio-and-risk.md#42-allocation-across-plans) · **Level:** run · **Case file:** `cases/allocation/max_open_positions.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, one session, burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). At 14:35 one scan proposes two range_break_long plans, on symbols 12 and 17. max_open_positions is 1; a position from an earlier plan of the day holds the slot at 14:35.

```bash
artha case run allocation.max_open_positions    # the expectations, pass or fail, and the output hash
artha case run allocation.max_open_positions --dump allocation --symbol 12    # the rows behind them, as JSON lines
artha case run allocation.max_open_positions --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6466 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.5996 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6175 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4262 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0588 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9618 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 4 times, the last at day 0 14:55
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 6.8649 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1586 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0055 (> 0: fail); 5 times, the last at day 0 14:50
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7811 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4848 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2075 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7038 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.6652 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 0 14:50
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8691 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 2 times, the last at day 0 14:20
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6386 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3989 (>= 0.4: fail); intraday.vwap_dist_atr = 2.1935 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0003 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.5233 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:30
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.457 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.6747 (>= -0.3: fail); 3 times, the last at day 0 14:50
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.last_vs_high_30m_atr = -1.6282 (>= -0.3: fail); 2 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6207 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3871 (>= 0.4: fail); intraday.vwap_dist_atr = 2.0233 (in [-0.3, 0.8]: fail)
- day 0 14:35 — plan 5 `range_break_long` (real): entry stop_limit 369.48, stop 367.95, target 373.08, R/share 1.71, P(target) 0.3062 (uncalibrated), E[R net, lo] -0.32; final status rejected
- day 0 14:35 — plan 6 `range_break_long` (real): entry stop_limit 30.99, stop 30.88, target 31.24, R/share 0.12, P(target) 0.2891 (uncalibrated), E[R net, lo] -0.8759; final status rejected
- day 0 14:35 — sizing of plan 5: qty 0 = the smallest of risk 130, cash 242, position cap 27, liquidity 16504, bucket 9 (Kelly scale 1); binding bound slots
- day 0 14:35 — sizing of plan 6: qty 0 = the smallest of risk 1408, cash 2889, position cap 322, liquidity 7711, bucket 117 (Kelly scale 1); binding bound slots
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7541 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1959 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2453 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:45
- day 0 14:35 — risk decision 5 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)
- day 0 14:35 — risk decision 6 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.0661 (<= 2: fail)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.0834 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.3472 (>= -0.3: fail); 3 times, the last at day 0 14:55
- day 0 14:55 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.last_vs_high_30m_atr = -0.7004 (>= -0.3: fail)
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.efficiency_30m = 0.2401 (>= 0.4: fail); intraday.rvol_tod = 0.5041 (>= 1: fail); 5 times, the last at day 0 15:40
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.9024 (>= 1: fail); intraday.efficiency_30m = 0.2632 (>= 0.4: fail); day_type.p_trend_up = 0.4559 (>= 0.5: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.2698 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:10 — plan 9 `power_hour_long` (real): entry limit 31.24, stop 31.14, target 31.41, R/share 0.11, P(target) 0.3792 (uncalibrated), E[R net, lo] -0.8251; final status rejected
- day 0 15:10 — sizing of plan 9: qty 0 = the smallest of risk 1503, cash 2579, position cap 320, liquidity 7612, bucket 3 (Kelly scale 1); binding bound slots
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.rvol_tod = 0.5002 (>= 1: fail); 4 times, the last at day 0 15:25
- day 0 15:10 — risk decision 9 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)
- day 0 15:25 — plan 13 `power_hour_long` (real): entry limit 31.27, stop 31.17, target 31.44, R/share 0.11, P(target) 0.2991 (uncalibrated), E[R net, lo] -0.857; final status rejected
- day 0 15:25 — sizing of plan 13: qty 0 = the smallest of risk 1497, cash 2577, position cap 319, liquidity 7567, bucket 3 (Kelly scale 1); binding bound slots
- day 0 15:25 — risk decision 13 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)

**Every check of risk decision 5** (rejected, day 0 14:35, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 171 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 90012 | pass |
| 16 | `bucket_envelope` | 9988 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10001.32 | pass |
| 19 | `sector_cap` | 0 | 30003.96 | pass |
| 20 | `gross_exposure` | 10001.2 | 70009.24 | pass |
| 21 | `max_open_positions` | 2 | 1 | **fail** |
| 22 | `open_risk` | 37.4 | 2000.264 | pass |
| 23 | `liquidity_cap` | 0 | 66332 | pass |
| 24 | `spread_wide` | 1.6239 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = slots, `minute` = 305, `qty` = 0, `symbol` = 12 | `binding` = slots, `minute` = 305, `qty` = 0, `symbol` = 12 | pass | positions plus working entries already fill max_open_positions = 1: no slot |
| allocation | `binding` = slots, `minute` = 305, `qty` = 0, `symbol` = 17 | `binding` = slots, `minute` = 305, `qty` = 0, `symbol` = 17 | pass | the second plan too |

**Why:** Funding stops when max_open_positions (positions plus working entries) would be exceeded; later plans get qty 0 with the bound that stopped them.

<!-- case:allocation.max_open_positions end -->

<!-- case:allocation.max_open_risk begin -->
### `allocation.max_open_risk`

**The open-risk budget left after the first plan caps the second**

**Shows:** [docs/09-portfolio-and-risk.md#42-allocation-across-plans](../09-portfolio-and-risk.md#42-allocation-across-plans) · **Level:** run · **Case file:** `cases/allocation/max_open_risk.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, one session, burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). At 14:35 one scan proposes two range_break_long plans, on symbols 12 and 17. max_open_risk is 0.4 % of equity ($400); the position and afternoon-bucket limits are widened. The control run keeps the default max_open_risk.

```bash
artha case run allocation.max_open_risk    # the expectations, pass or fail, and the output hash
artha case run allocation.max_open_risk --dump allocation --symbol 12    # the rows behind them, as JSON lines
artha case run allocation.max_open_risk --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6466 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.5996 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6175 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4262 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0588 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9618 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 4 times, the last at day 0 14:55
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 6.8649 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1586 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0055 (> 0: fail); 5 times, the last at day 0 14:50
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7811 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4848 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2075 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7038 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.6652 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 0 14:50
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8691 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 2 times, the last at day 0 14:20
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6386 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3989 (>= 0.4: fail); intraday.vwap_dist_atr = 2.1935 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0003 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.5233 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:30
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.457 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.6747 (>= -0.3: fail); 3 times, the last at day 0 14:50
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.last_vs_high_30m_atr = -1.6282 (>= -0.3: fail); 2 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6207 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3871 (>= 0.4: fail); intraday.vwap_dist_atr = 2.0233 (in [-0.3, 0.8]: fail)
- day 0 14:35 — plan 6 `range_break_long` (real): entry stop_limit 369.48, stop 367.95, target 373.08, R/share 1.71, P(target) 0.3062 (uncalibrated), E[R net, lo] -0.32; final status rejected
- day 0 14:35 — plan 7 `range_break_long` (real): entry stop_limit 30.99, stop 30.88, target 31.24, R/share 0.12, P(target) 0.2891 (uncalibrated), E[R net, lo] -0.8759; final status rejected
- day 0 14:35 — sizing of plan 6: qty 130 = the smallest of risk 130, cash 269, position cap 270, liquidity 16504, bucket 2447 (Kelly scale 1); binding bound risk
- day 0 14:35 — sizing of plan 7: qty 848 = the smallest of risk 848, cash 1659, position cap 3225, liquidity 7711, bucket 27629 (Kelly scale 1); binding bound risk
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7541 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1959 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2453 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:45
- day 0 14:35 — risk decision 6 on a plan subject: rejected by `symbol_concentration` (value 48055.8, limit 10000), `sector_cap` (value 48055.8, limit 30000)
- day 0 14:35 — risk decision 7 on a plan subject: rejected by `symbol_concentration` (value 26288, limit 10000)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.0661 (<= 2: fail)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.0834 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.3472 (>= -0.3: fail); 3 times, the last at day 0 14:55
- day 0 14:55 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.last_vs_high_30m_atr = -0.7004 (>= -0.3: fail)
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.efficiency_30m = 0.2401 (>= 0.4: fail); intraday.rvol_tod = 0.5041 (>= 1: fail); 5 times, the last at day 0 15:40
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.9024 (>= 1: fail); intraday.efficiency_30m = 0.2632 (>= 0.4: fail); day_type.p_trend_up = 0.4559 (>= 0.5: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.2698 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:10 — plan 10 `power_hour_long` (real): entry limit 31.24, stop 31.14, target 31.41, R/share 0.11, P(target) 0.3792 (uncalibrated), E[R net, lo] -0.8251; final status rejected
- day 0 15:10 — sizing of plan 10: qty 0 = the smallest of risk 1503, cash 2898, position cap 3200, liquidity 7612, bucket 3 (Kelly scale 1); binding bound min_notional
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.rvol_tod = 0.5002 (>= 1: fail); 4 times, the last at day 0 15:25
- day 0 15:10 — risk decision 10 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 14 `power_hour_long` (real): entry limit 31.27, stop 31.17, target 31.44, R/share 0.11, P(target) 0.2991 (uncalibrated), E[R net, lo] -0.857; final status rejected
- day 0 15:25 — sizing of plan 14: qty 0 = the smallest of risk 1497, cash 2895, position cap 3196, liquidity 7567, bucket 3 (Kelly scale 1); binding bound min_notional
- day 0 15:25 — risk decision 14 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)

**Every check of risk decision 6** (rejected, day 0 14:35, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 369.66 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 130 | 0 | pass |
| 14 | `invalid_stop` | 171 | 3 | pass |
| 15 | `insufficient_cash` | 48296.079 | 100000 | pass |
| 16 | `bucket_envelope` | 48296.079 | 909090.9091 | pass |
| 17 | `position_cap` | 48055.8 | 100000 | pass |
| 18 | `symbol_concentration` | 48055.8 | 10000 | **fail** |
| 19 | `sector_cap` | 48055.8 | 30000 | **fail** |
| 20 | `gross_exposure` | 48055.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 249.3811 | 400 | pass |
| 23 | `liquidity_cap` | 130 | 66332 | pass |
| 24 | `spread_wide` | 1.6239 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = risk, `minute` = 305, `notional` = 48055.8, `qty` = 130, `qty_by_bucket` = 2447, `qty_by_cash` = 269, `qty_by_risk` = 130, `rank` = 1, `risk` = 249.3811, `symbol` = 12, `utility` = -0.32 | `binding` = risk, `minute` = 305, `notional` = 48055.8, `qty` = 130, `qty_by_bucket` = 2447, `qty_by_cash` = 269, `qty_by_risk` = 130, `rank` = 1, `risk` = 249.3811, `symbol` = 12, `utility` = -0.32 | pass | the first plan takes $249 of open risk |
| allocation | `binding` = risk, `minute` = 305, `notional` = 26288, `qty` = 848, `qty_by_bucket` = 27629, `qty_by_cash` = 1659, `qty_by_risk` = 848, `rank` = 2, `risk` = 150.5183, `symbol` = 17, `utility` = -0.8759 | `binding` = risk, `minute` = 305, `notional` = 26288, `qty` = 848, `qty_by_bucket` = 27629, `qty_by_cash` = 1659, `qty_by_risk` = 848, `rank` = 2, `risk` = 150.5183, `symbol` = 17, `utility` = -0.8759 | pass | the second plan's risk is cut to the $400 budget (0.4 % of equity) less what the first used |

**Why:** Open risk is consumed as the pass goes: the second plan is sized so that the total stays within max_open_risk.

**Try changing:** the control run is this case with `policy.buckets.afternoon.weight_num` = 1000, `policy.max_position_frac` = 1, `strategies.range_revert_long.enabled` = true (its `[control]` table). The rows marked (control) above are its results; `artha case run allocation.max_open_risk --dump <kind> --control` prints its rows.

<!-- case:allocation.max_open_risk end -->

<!-- case:allocation.two_plans_one_bucket begin -->
### `allocation.two_plans_one_bucket`

**Two plans in one scan share the afternoon bucket: the better plan is funded first and the second gets what is left**

**Shows:** [docs/09-portfolio-and-risk.md#42-allocation-across-plans](../09-portfolio-and-risk.md#42-allocation-across-plans) · **Level:** run · **Case file:** `cases/allocation/two_plans_one_bucket.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, one session, burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). At 14:35 one scan proposes two range_break_long plans, on symbols 12 and 17. Default limits.

```bash
artha case run allocation.two_plans_one_bucket    # the expectations, pass or fail, and the output hash
artha case run allocation.two_plans_one_bucket --dump allocation --symbol 12    # the rows behind them, as JSON lines
artha case run allocation.two_plans_one_bucket --keep    # store the run so the console can open it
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
- day 0 14:35 — plan 5 `range_break_long` (real): entry stop_limit 30.99, stop 30.88, target 31.24, R/share 0.12, P(target) 0.2891 (uncalibrated), E[R net, lo] -0.8759; final status rejected
- day 0 14:35 — sizing of plan 4: qty 9 = the smallest of risk 130, cash 242, position cap 27, liquidity 16504, bucket 9 (Kelly scale 1); binding bound bucket
- day 0 14:35 — sizing of plan 5: qty 0 = the smallest of risk 1408, cash 2781, position cap 322, liquidity 7711, bucket 9 (Kelly scale 1); binding bound min_notional
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.7541 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.1959 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2453 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:45
- day 0 14:35 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 14:35 — risk decision 5 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 14:35 — order 10 (entry) buy stop_limit (stop 369.66, limit 369.75) × 9: new → filled
- day 0 14:35 — order 11 (stop_loss) sell stop at 367.95 × 0: held → new → cancelled (oco)
- day 0 14:35 — order 12 (take_profit) sell limit at 373.08 × 9: held → new → filled
- day 0 14:36 — fill of order 10 (entry): buy × 9 at 369.7 (reference 369.48, slippage 5.9543 bp, fees 0)
- day 0 14:36 — ledger `release`: reserved -3327.75; balances after: settled 90012, unsettled 0, reserved 0
- day 0 14:36 — ledger `buy`: settled -3327.3; balances after: settled 86684.7, unsettled 0, reserved 0
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.0834 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.3472 (>= -0.3: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.9024 (>= 1: fail); intraday.efficiency_30m = 0.2632 (>= 0.4: fail); day_type.p_trend_up = 0.4559 (>= 0.5: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.2698 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:10 — plan 8 `power_hour_long` (real): entry limit 31.24, stop 31.14, target 31.41, R/share 0.11, P(target) 0.3792 (uncalibrated), E[R net, lo] -0.8251; final status rejected
- day 0 15:10 — sizing of plan 8: qty 0 = the smallest of risk 1503, cash 2474, position cap 320, liquidity 7612, bucket 3 (Kelly scale 1); binding bound min_notional
- day 0 15:10 — risk decision 8 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:11 — fill of order 12 (take_profit): sell × 9 at 373.08 (reference 373.08, slippage 0 bp, fees 0.0948)
- day 0 15:11 — ledger `sell`: unsettled 3357.6252, settles on 2025-01-03; balances after: settled 77700.62, unsettled 13413.5091, reserved 0
- day 0 15:11 — trade closed by target: 9 shares, entry 369.7, exit 373.08, net 30.3252, R 1.9704
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.rvol_tod = 0.5021 (>= 1: fail); 3 times, the last at day 0 15:25
- day 0 15:25 — plan 12 `power_hour_long` (real): entry limit 31.27, stop 31.17, target 31.44, R/share 0.11, P(target) 0.2991 (uncalibrated), E[R net, lo] -0.857; final status rejected
- day 0 15:25 — sizing of plan 12: qty 0 = the smallest of risk 1497, cash 2471, position cap 319, liquidity 7567, bucket 3 (Kelly scale 1); binding bound min_notional
- day 0 15:25 — risk decision 12 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:30 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.efficiency_30m = 0.3741 (>= 0.4: fail); intraday.rvol_tod = 0.4985 (>= 1: fail); 3 times, the last at day 0 15:40

**Every check of risk decision 5** (rejected, day 0 14:35, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 31 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 12 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 86684.25 | pass |
| 16 | `bucket_envelope` | 13315.75 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10001.32 | pass |
| 19 | `sector_cap` | 0 | 30003.96 | pass |
| 20 | `gross_exposure` | 13328.95 | 70009.24 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 54.6648 | 2000.264 | pass |
| 23 | `liquidity_cap` | 0 | 15047 | pass |
| 24 | `spread_wide` | 6.4537 | 25 | pass |
| 25 | `order_rate` | 1 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -55 | 0 | pass |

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
| allocation | `binding` = bucket, `minute` = 305, `notional` = 3326.94, `qty` = 9, `qty_by_bucket` = 9, `qty_by_cash` = 242, `qty_by_risk` = 130, `rank` = 1, `risk` = 17.2648, `symbol` = 12, `utility` = -0.32 | `binding` = bucket, `minute` = 305, `notional` = 3326.94, `qty` = 9, `qty_by_bucket` = 9, `qty_by_cash` = 242, `qty_by_risk` = 130, `rank` = 1, `risk` = 17.2648, `symbol` = 12, `utility` = -0.32 | pass | the plan with the higher lower-bound expected R ranks first; the bucket's remaining envelope binds it |
| allocation | `binding` = min_notional, `minute` = 305, `notional` = 0, `qty` = 0, `qty_by_bucket` = 9, `qty_by_cash` = 2781, `qty_by_risk` = 1408, `rank` = 2, `risk` = 0, `symbol` = 17, `utility` = -0.8759 | `binding` = min_notional, `minute` = 305, `notional` = 0, `qty` = 0, `qty_by_bucket` = 9, `qty_by_cash` = 2781, `qty_by_risk` = 1408, `rank` = 2, `risk` = 0, `symbol` = 17, `utility` = -0.8759 | pass | the second plan is sized after the first: the bucket has too little left, and below min_notional its quantity is zero |

**Why:** The allocator orders the scan's proposed plans by utility = exp_r_net_lo and sizes each against the portfolio as it would be after the plans already funded in this pass.

<!-- case:allocation.two_plans_one_bucket end -->

