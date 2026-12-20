# Cases: sizing one plan

A plan's quantity is the smallest of five bounds, each rounded down to whole shares ([09 §4.1](../09-portfolio-and-risk.md#41-size-of-one-plan)). With `E` the entry reference price and `loss = r_per_share + est_cost_per_share`:

| Bound | Formula |
|---|---|
| `qty_by_risk` | `f × equity_at_open / loss`, with `f = min(risk_per_trade, kelly_fraction × f*)` and `f* = exp_r_net_lo / r2_net_lo` when Kelly is on, `f = risk_per_trade` when it is off |
| `qty_by_cash` | `available / (E × (1 + market_buffer))` |
| `qty_by_position_cap` | `max_position_frac × equity_at_open / E` |
| `qty_by_liquidity` | `min(max_adv_frac × adv20, max_participation × avg_minute_volume × fill_minutes)` |
| `qty_by_bucket` | `(envelope − used − reserved) / E` |

The **binding** bound is the smallest. `kelly` binds when the Kelly term set `f` and risk is the smallest, or when `f* ≤ 0`. `slots` binds when no position slot is left, `min_notional` when `qty × E` is under $500, and `zero` when nothing can be sized at all. Each case changes the configuration just enough for one bound to bind, and its sizing step shows all the bounds side by side.

**Try it yourself** (each edit was run when this page was written):

- `sizing.position_cap` with `policy.max_position_frac = 0.5`: the position cap rises from 195 to 976 shares, and the bucket bound (264) binds instead.
- `sizing.risk` with `policy.risk_per_trade = 0.02`: the risk bound rises from 1,753 to 10,189 shares, and cash binds at 1,941.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:sizing.bucket begin -->
### `sizing.bucket`

**The bucket bound binds: (envelope - used - reserved) / E**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/bucket.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). max_position_frac is raised to 1 and the afternoon bucket's weight lowered to 1, so that its envelope is the smallest bound.

![Scripted path of sizing.bucket: price against minute of session, fills in red](../assets/cases/sizing.bucket.svg)

```bash
artha case run sizing.bucket    # the expectations, pass or fail, and the output hash
artha case run sizing.bucket --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.bucket --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status closed
- day 0 14:20 — sizing of plan 1: qty 17 = the smallest of risk 1753, cash 1942, position cap 1952, liquidity 10604, bucket 17 (Kelly scale 1); binding bound bucket
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy stop_limit (stop 51.22, limit 51.23) × 17: new → filled
- day 0 14:20 — order 2 (stop_loss) sell stop at 51.13 × 0: held → new → cancelled (oco)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.4 × 17: held → new → filled
- day 0 14:20 — ledger `reserve`: reserved 870.91; balances after: settled 100000, unsettled 0, reserved 870.91
- day 0 14:25 — fill of order 1 (entry): buy × 17 at 51.23 (reference 51.21, slippage 3.9055 bp, fees 0); its bar 14:24–14:25: open 51.22, high 51.23, low 51.22, close 51.23, volume 4503
- day 0 14:25 — ledger `release`: reserved -870.91; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:25 — ledger `buy`: settled -870.91; balances after: settled 99129.09, unsettled 0, reserved 0
- day 0 14:36 — fill of order 3 (take_profit): sell × 17 at 51.4 (reference 51.4, slippage 0 bp, fees 0.0271); its bar 14:35–14:36: open 51.41, high 51.44, low 51.41, close 51.44, volume 5938
- day 0 14:36 — ledger `sell`: unsettled 873.7729, settles on 2025-01-03; balances after: settled 99129.09, unsettled 873.7729, reserved 0
- day 0 14:36 — trade closed by target: 17 shares, entry 51.23, exit 51.4, net 2.8629, R 1.8712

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
| 13 | `zero_quantity` | 17 | 0 | pass |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 875.0937 | 100000 | pass |
| 16 | `bucket_envelope` | 875.0937 | 909.0909 | pass |
| 17 | `position_cap` | 870.74 | 100000 | pass |
| 18 | `symbol_concentration` | 870.74 | 10000 | pass |
| 19 | `sector_cap` | 870.74 | 30000 | pass |
| 20 | `gross_exposure` | 870.74 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 2.4232 | 2000 | pass |
| 23 | `liquidity_cap` | 17 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = bucket, `kelly_scale` = 1, `notional` = 870.74, `qty` = 17, `qty_by_bucket` = 17, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 2.4232, `strategy` = range_break_long, `symbol` = 3 | `binding` = bucket, `kelly_scale` = 1, `notional` = 870.74, `qty` = 17, `qty_by_bucket` = 17, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 2.4232, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, bucket binds |

**Why:** qty_by_bucket = (envelope - used - reserved) / E; the envelope is floor(equity at open x weight_num / weight_den).

<!-- case:sizing.bucket end -->

<!-- case:sizing.cash begin -->
### `sizing.cash`

**The cash bound binds: available cash / (E x (1 + market_buffer))**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/cash.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). A manual position of 1,500 shares of symbol 4 at $40.00 ($60,000, bought at 09:45) leaves about $40,000 of cash; the position, symbol, sector and bucket limits widened so that cash is the smallest bound.

![Scripted path of sizing.cash: price against minute of session, fills in red](../assets/cases/sizing.cash.svg)

```bash
artha case run sizing.cash    # the expectations, pass or fail, and the output hash
artha case run sizing.cash --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.cash --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 09:45 — order 1 (entry) buy market × 1500: new → partially_filled → filled
- day 0 09:45 — order 2 (stop_loss) sell stop at 39.5 × 1500: held → new → cancelled (exit: SessionEnd)
- day 0 09:45 — ledger `reserve`: reserved 60315.075; balances after: settled 100000, unsettled 0, reserved 60315.075
- day 0 09:46 — fill of order 1 (entry): buy × 1437 at 40 (reference 40, slippage 0 bp, fees 0); its bar 09:45–09:46: open 40, high 40, low 40, close 40, volume 14374
- day 0 09:46 — ledger `release`: reserved -57781.8418; balances after: settled 100000, unsettled 0, reserved 2533.2332
- day 0 09:46 — ledger `buy`: settled -57480; balances after: settled 42520, unsettled 0, reserved 2533.2332
- day 0 09:47 — fill of order 1 (entry): buy × 63 at 40 (reference 40, slippage 0 bp, fees 0); its bar 09:46–09:47: open 40, high 40, low 40, close 40, volume 3537
- day 0 09:47 — ledger `release`: reserved -2533.2332; balances after: settled 42520, unsettled 0, reserved 0
- day 0 09:47 — ledger `buy`: settled -2520; balances after: settled 40000, unsettled 0, reserved 0
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status rejected
- day 0 14:20 — sizing of plan 1: qty 777 = the smallest of risk 1753, cash 777, position cap 1952, liquidity 10604, bucket 17660 (Kelly scale 1); binding bound cash
- day 0 14:20 — risk decision 2 on a plan subject: rejected by `gross_exposure` (value 99797.94, limit 70000)
- day 0 14:25 — plan 2 `range_break_long` (real): entry stop_limit 51.23, stop 51.13, target 51.46, R/share 0.11, P(target) 0.4382 (uncalibrated), E[R net, lo] -0.6737; final status rejected
- day 0 14:25 — sizing of plan 2: qty 776 = the smallest of risk 1536, cash 776, position cap 1951, liquidity 10671, bucket 17653 (Kelly scale 1); binding bound cash
- day 0 14:25 — risk decision 3 on a plan subject: rejected by `gross_exposure` (value 99762.24, limit 70000)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.3747 (<= 2: fail)
- day 0 15:50 — risk decision 4 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 1500: new → partially_filled → filled
- day 0 15:51 — fill of order 3 (exit): sell × 973 at 40 (reference 40, slippage 0 bp, fees 1.2435); its bar 15:50–15:51: open 40, high 40, low 40, close 40, volume 9736
- day 0 15:51 — ledger `sell`: unsettled 38918.7565, settles on 2025-01-03; balances after: settled 40000, unsettled 38918.7565, reserved 0
- day 0 15:52 — fill of order 3 (exit): sell × 527 at 40 (reference 40, slippage 0 bp, fees 0.6735); its bar 15:51–15:52: open 40, high 40, low 40, close 40, volume 24304
- day 0 15:52 — ledger `sell`: unsettled 21079.3265, settles on 2025-01-03; balances after: settled 40000, unsettled 59998.083, reserved 0
- day 0 15:52 — trade closed by session_end: 1500 shares, entry 40, exit 40, net -1.917, R -0.0026

**Every check of risk decision 2** (rejected, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 777 | 0 | pass |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 39996.9297 | 40000 | pass |
| 16 | `bucket_envelope` | 39996.9297 | 909090.9091 | pass |
| 17 | `position_cap` | 39797.94 | 100000 | pass |
| 18 | `symbol_concentration` | 39797.94 | 100000 | pass |
| 19 | `sector_cap` | 99797.94 | 100000 | pass |
| 20 | `gross_exposure` | 99797.94 | 70000 | **fail** |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 860.7528 | 2000 | pass |
| 23 | `liquidity_cap` | 777 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 09:45, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 40.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 1500 | 0 | pass |
| 14 | `invalid_stop` | 51 | 3 | pass |
| 15 | `insufficient_cash` | 60315.075 | 100000 | pass |
| 16 | `bucket_envelope` | 60315.075 | 909090.9091 | pass |
| 17 | `position_cap` | 60015 | 100000 | pass |
| 18 | `symbol_concentration` | 60015 | 100000 | pass |
| 19 | `sector_cap` | 60015 | 100000 | pass |
| 20 | `gross_exposure` | 60015 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 765 | 2000 | pass |
| 23 | `liquidity_cap` | 1500 | 16455 | pass |
| 24 | `spread_wide` | 5 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -365 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = cash, `kelly_scale` = 1, `notional` = 39797.94, `qty` = 777, `qty_by_bucket` = 17660, `qty_by_cash` = 777, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 110.7528, `strategy` = range_break_long, `symbol` = 3 | `binding` = cash, `kelly_scale` = 1, `notional` = 39797.94, `qty` = 777, `qty_by_bucket` = 17660, `qty_by_cash` = 777, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 110.7528, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, cash binds |

**Why:** qty_by_cash = available / (E x 1.005), available = settled - reserved.

<!-- case:sizing.cash end -->

<!-- case:sizing.kelly begin -->
### `sizing.kelly`

**Kelly sizing: f* <= 0 gives zero quantity with binding Kelly**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/kelly.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). Kelly sizing is switched on (the exercise preset switches it off).

![Scripted path of sizing.kelly: price against minute of session, fills in red](../assets/cases/sizing.kelly.svg)

```bash
artha case run sizing.kelly    # the expectations, pass or fail, and the output hash
artha case run sizing.kelly --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.kelly --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status rejected
- day 0 14:20 — sizing of plan 1: qty 0 = the smallest of risk 0, cash 1942, position cap 195, liquidity 10604, bucket 264 (Kelly scale 0); binding bound kelly
- day 0 14:20 — risk decision 1 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 14:25 — plan 2 `range_break_long` (real): entry stop_limit 51.23, stop 51.13, target 51.46, R/share 0.11, P(target) 0.4382 (uncalibrated), E[R net, lo] -0.6737; final status rejected
- day 0 14:25 — sizing of plan 2: qty 0 = the smallest of risk 0, cash 1941, position cap 195, liquidity 10671, bucket 264 (Kelly scale 0); binding bound kelly
- day 0 14:25 — risk decision 2 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.3747 (<= 2: fail)

**Every check of risk decision 1** (rejected, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 100000 | pass |
| 16 | `bucket_envelope` | 0 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000 | pass |
| 19 | `sector_cap` | 0 | 30000 | pass |
| 20 | `gross_exposure` | 0 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2000 | pass |
| 23 | `liquidity_cap` | 0 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = kelly, `kelly_scale` = 0, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 0, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | `binding` = kelly, `kelly_scale` = 0, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 0, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, kelly binds |
| plan | `outcome.exp_r_net_lo` = -0.8794, `outcome.r2_net_lo` = 3.0216, `strategy` = range_break_long, `symbol` = 3 | `outcome.exp_r_net_lo` = -0.8794, `outcome.r2_net_lo` = 3.0216, `strategy` = range_break_long, `symbol` = 3 | pass | the plan's lower expected R is negative, so f* <= 0 |
| allocation (control) | `binding` = position_cap, `kelly_scale` = 1, `qty` = 195, `strategy` = range_break_long, `symbol` = 3 | `binding` = position_cap, `kelly_scale` = 1, `qty` = 195, `strategy` = range_break_long, `symbol` = 3 | pass | Kelly off (control): fixed-fraction sizing gives a positive quantity for the same plan |

**Why:** With Kelly on, f = min(risk_per_trade, kelly_fraction x f*), f* = exp_r_net_lo / r2_net_lo. This plan's lower expected R is negative (the exercise preset admits it with min_edge = -1), so f* <= 0 and the quantity is zero with binding Kelly.

**Try changing:** the control run is this case with `policy.kelly_enabled` = false (its `[control]` table). The rows marked (control) above are its results; `artha case run sizing.kelly --dump <kind> --control` prints its rows.

<!-- case:sizing.kelly end -->

<!-- case:sizing.liquidity begin -->
### `sizing.liquidity`

**The liquidity bound binds: min(max_adv_frac x adv20, participation x minute volume x fill minutes)**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/liquidity.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). max_adv_frac is lowered to 0.001 % of ADV and the position and bucket limits widened.

![Scripted path of sizing.liquidity: price against minute of session, fills in red](../assets/cases/sizing.liquidity.svg)

```bash
artha case run sizing.liquidity    # the expectations, pass or fail, and the output hash
artha case run sizing.liquidity --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.liquidity --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status closed
- day 0 14:20 — sizing of plan 1: qty 99 = the smallest of risk 1753, cash 1942, position cap 1952, liquidity 99, bucket 17660 (Kelly scale 1); binding bound liquidity
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy stop_limit (stop 51.22, limit 51.23) × 99: new → filled
- day 0 14:20 — order 2 (stop_loss) sell stop at 51.13 × 0: held → new → cancelled (oco)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.4 × 99: held → new → filled
- day 0 14:20 — ledger `reserve`: reserved 5071.77; balances after: settled 100000, unsettled 0, reserved 5071.77
- day 0 14:25 — fill of order 1 (entry): buy × 99 at 51.23 (reference 51.21, slippage 3.9055 bp, fees 0); its bar 14:24–14:25: open 51.22, high 51.23, low 51.22, close 51.23, volume 4503
- day 0 14:25 — ledger `release`: reserved -5071.77; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:25 — ledger `buy`: settled -5071.77; balances after: settled 94928.23, unsettled 0, reserved 0
- day 0 14:36 — fill of order 3 (take_profit): sell × 99 at 51.4 (reference 51.4, slippage 0 bp, fees 0.1579); its bar 14:35–14:36: open 51.41, high 51.44, low 51.41, close 51.44, volume 5938
- day 0 14:36 — ledger `sell`: unsettled 5088.4421, settles on 2025-01-03; balances after: settled 94928.23, unsettled 5088.4421, reserved 0
- day 0 14:36 — trade closed by target: 99 shares, entry 51.23, exit 51.4, net 16.6721, R 1.8712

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
| 13 | `zero_quantity` | 99 | 0 | pass |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 5096.1339 | 100000 | pass |
| 16 | `bucket_envelope` | 5096.1339 | 909090.9091 | pass |
| 17 | `position_cap` | 5070.78 | 100000 | pass |
| 18 | `symbol_concentration` | 5070.78 | 10000 | pass |
| 19 | `sector_cap` | 5070.78 | 30000 | pass |
| 20 | `gross_exposure` | 5070.78 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 14.1114 | 2000 | pass |
| 23 | `liquidity_cap` | 99 | 99 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = liquidity, `kelly_scale` = 1, `notional` = 5070.78, `qty` = 99, `qty_by_bucket` = 17660, `qty_by_cash` = 1942, `qty_by_liquidity` = 99, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 14.1114, `strategy` = range_break_long, `symbol` = 3 | `binding` = liquidity, `kelly_scale` = 1, `notional` = 5070.78, `qty` = 99, `qty_by_bucket` = 17660, `qty_by_cash` = 1942, `qty_by_liquidity` = 99, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 14.1114, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, liquidity binds |

**Why:** qty_by_liquidity = min(max_adv_frac x adv20, max_participation x average minute volume x fill_minutes) is the smallest bound.

<!-- case:sizing.liquidity end -->

<!-- case:sizing.min_notional begin -->
### `sizing.min_notional`

**Below min_notional the quantity is zero: binding MinNotional**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/min_notional.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). min_notional is raised to $1,000,000.

![Scripted path of sizing.min_notional: price against minute of session, fills in red](../assets/cases/sizing.min_notional.svg)

```bash
artha case run sizing.min_notional    # the expectations, pass or fail, and the output hash
artha case run sizing.min_notional --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.min_notional --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status rejected
- day 0 14:20 — sizing of plan 1: qty 0 = the smallest of risk 1753, cash 1942, position cap 195, liquidity 10604, bucket 264 (Kelly scale 1); binding bound min_notional
- day 0 14:20 — risk decision 1 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 14:25 — plan 2 `range_break_long` (real): entry stop_limit 51.23, stop 51.13, target 51.46, R/share 0.11, P(target) 0.4382 (uncalibrated), E[R net, lo] -0.6737; final status rejected
- day 0 14:25 — sizing of plan 2: qty 0 = the smallest of risk 1536, cash 1941, position cap 195, liquidity 10671, bucket 264 (Kelly scale 1); binding bound min_notional
- day 0 14:25 — risk decision 2 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.3747 (<= 2: fail)

**Every check of risk decision 1** (rejected, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 100000 | pass |
| 16 | `bucket_envelope` | 0 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000 | pass |
| 19 | `sector_cap` | 0 | 30000 | pass |
| 20 | `gross_exposure` | 0 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2000 | pass |
| 23 | `liquidity_cap` | 0 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = min_notional, `kelly_scale` = 1, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | `binding` = min_notional, `kelly_scale` = 1, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, min_notional binds |
| decision | `approved` = false, `check.zero_quantity.binding` = min_notional, `failed` = [zero_quantity], `subject_kind` = plan, `symbol` = 3 | `approved` = false, `check.zero_quantity.binding` = min_notional, `failed` = [zero_quantity], `subject_kind` = plan, `symbol` = 3 | pass | the ZeroQuantity check carries the binding bound as its evidence |

**Why:** The sized quantity times E is below min_notional, so qty = 0 and the binding bound is MinNotional; the plan is then rejected by ZeroQuantity.

<!-- case:sizing.min_notional end -->

<!-- case:sizing.position_cap begin -->
### `sizing.position_cap`

**The position cap binds: max_position_frac x equity / E is the smallest bound**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/position_cap.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). The exercise preset's defaults (risk_per_trade 0.25 %, max_position_frac 10 %).

![Scripted path of sizing.position_cap: price against minute of session, fills in red](../assets/cases/sizing.position_cap.svg)

```bash
artha case run sizing.position_cap    # the expectations, pass or fail, and the output hash
artha case run sizing.position_cap --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.position_cap --keep    # store the run so the console can open it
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
| allocation | `binding` = position_cap, `kelly_scale` = 1, `notional` = 9987.9, `qty` = 195, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 27.7951, `strategy` = range_break_long, `symbol` = 3 | `binding` = position_cap, `kelly_scale` = 1, `notional` = 9987.9, `qty` = 195, `qty_by_bucket` = 264, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 27.7951, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, position_cap binds |

**Why:** qty_by_position_cap = 0.1 x $100,000 / E is below the risk, cash, liquidity and bucket bounds.

<!-- case:sizing.position_cap end -->

<!-- case:sizing.risk begin -->
### `sizing.risk`

**The risk bound binds: f x equity / loss is the smallest bound**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/risk.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). max_position_frac is raised to 1 and the afternoon bucket's weight to 1000, so that the risk bound is the smallest.

![Scripted path of sizing.risk: price against minute of session, fills in red](../assets/cases/sizing.risk.svg)

```bash
artha case run sizing.risk    # the expectations, pass or fail, and the output hash
artha case run sizing.risk --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.risk --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status rejected
- day 0 14:20 — sizing of plan 1: qty 1753 = the smallest of risk 1753, cash 1942, position cap 1952, liquidity 10604, bucket 17660 (Kelly scale 1); binding bound risk
- day 0 14:20 — risk decision 1 on a plan subject: rejected by `symbol_concentration` (value 89788.66, limit 10000), `sector_cap` (value 89788.66, limit 30000), `gross_exposure` (value 89788.66, limit 70000)
- day 0 14:25 — plan 2 `range_break_long` (real): entry stop_limit 51.23, stop 51.13, target 51.46, R/share 0.11, P(target) 0.4382 (uncalibrated), E[R net, lo] -0.6737; final status rejected
- day 0 14:25 — sizing of plan 2: qty 1536 = the smallest of risk 1536, cash 1941, position cap 1951, liquidity 10671, bucket 17653 (Kelly scale 1); binding bound risk
- day 0 14:25 — risk decision 2 on a plan subject: rejected by `symbol_concentration` (value 78704.64, limit 10000), `sector_cap` (value 78704.64, limit 30000), `gross_exposure` (value 78704.64, limit 70000)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.3747 (<= 2: fail)

**Every check of risk decision 1** (rejected, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 1753 | 0 | pass |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 90237.6033 | 100000 | pass |
| 16 | `bucket_envelope` | 90237.6033 | 909090.9091 | pass |
| 17 | `position_cap` | 89788.66 | 100000 | pass |
| 18 | `symbol_concentration` | 89788.66 | 10000 | **fail** |
| 19 | `sector_cap` | 89788.66 | 30000 | **fail** |
| 20 | `gross_exposure` | 89788.66 | 70000 | **fail** |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 249.8709 | 2000 | pass |
| 23 | `liquidity_cap` | 1753 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = risk, `kelly_scale` = 1, `notional` = 89788.66, `qty` = 1753, `qty_by_bucket` = 17660, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 249.8709, `strategy` = range_break_long, `symbol` = 3 | `binding` = risk, `kelly_scale` = 1, `notional` = 89788.66, `qty` = 1753, `qty_by_bucket` = 17660, `qty_by_cash` = 1942, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 1952, `qty_by_risk` = 1753, `risk` = 249.8709, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, risk binds |

**Why:** With Kelly off (exercise preset) f = risk_per_trade = 0.25 %; qty_by_risk = 0.0025 x $100,000 / (r_per_share + est_cost_per_share).

<!-- case:sizing.risk end -->

<!-- case:sizing.slots begin -->
### `sizing.slots`

**No position slot left: binding Slots**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** run · **Case file:** `cases/sizing/slots.toml`

**Setup:** The range_break_long plan of playbook.range_break_target (seed 7, symbol 3, a scripted afternoon range break). max_open_positions is 1 and a manual position in symbol 4 (100 shares at $40.00, bought at 09:45) holds the only slot.

![Scripted path of sizing.slots: price against minute of session, fills in red](../assets/cases/sizing.slots.svg)

```bash
artha case run sizing.slots    # the expectations, pass or fail, and the output hash
artha case run sizing.slots --dump allocation --symbol 3    # the rows behind them, as JSON lines
artha case run sizing.slots --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 09:45 — order 1 (entry) buy market × 100: new → filled
- day 0 09:45 — order 2 (stop_loss) sell stop at 38 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 09:45 — ledger `reserve`: reserved 4021.005; balances after: settled 100000, unsettled 0, reserved 4021.005
- day 0 09:46 — fill of order 1 (entry): buy × 100 at 40 (reference 40, slippage 0 bp, fees 0); its bar 09:45–09:46: open 40, high 40, low 40, close 40, volume 14374
- day 0 09:46 — ledger `release`: reserved -4021.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:46 — ledger `buy`: settled -4000; balances after: settled 96000, unsettled 0, reserved 0
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.6884 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.21, stop 51.13, target 51.4, R/share 0.09, P(target) 0.4458 (uncalibrated), E[R net, lo] -0.8794; final status rejected
- day 0 14:20 — sizing of plan 1: qty 0 = the smallest of risk 1753, cash 1864, position cap 195, liquidity 10604, bucket 264 (Kelly scale 1); binding bound slots
- day 0 14:20 — risk decision 2 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)
- day 0 14:25 — plan 2 `range_break_long` (real): entry stop_limit 51.23, stop 51.13, target 51.46, R/share 0.11, P(target) 0.4382 (uncalibrated), E[R net, lo] -0.6737; final status rejected
- day 0 14:25 — sizing of plan 2: qty 0 = the smallest of risk 1536, cash 1864, position cap 195, liquidity 10671, bucket 264 (Kelly scale 1); binding bound slots
- day 0 14:25 — risk decision 3 on a plan subject: rejected by `zero_quantity` (value 0, limit 0), `max_open_positions` (value 2, limit 1)
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.3747 (<= 2: fail)
- day 0 15:50 — risk decision 4 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 100 at 40 (reference 40, slippage 0 bp, fees 0.1278); its bar 15:50–15:51: open 40, high 40, low 40, close 40, volume 9736
- day 0 15:51 — ledger `sell`: unsettled 3999.8722, settles on 2025-01-03; balances after: settled 96000, unsettled 3999.8722, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 40, exit 40, net -0.1278, R -0.0006

**Every check of risk decision 2** (rejected, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 9 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 96000 | pass |
| 16 | `bucket_envelope` | 0 | 13636.3636 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000 | pass |
| 19 | `sector_cap` | 4000 | 30000 | pass |
| 20 | `gross_exposure` | 4000 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 1 | **fail** |
| 22 | `open_risk` | 200 | 2000 | pass |
| 23 | `liquidity_cap` | 0 | 49902 | pass |
| 24 | `spread_wide` | 3.9055 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 09:45, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 40.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 201 | 3 | pass |
| 15 | `insufficient_cash` | 4021.005 | 100000 | pass |
| 16 | `bucket_envelope` | 4021.005 | 22727.2727 | pass |
| 17 | `position_cap` | 4001 | 10000 | pass |
| 18 | `symbol_concentration` | 4001 | 10000 | pass |
| 19 | `sector_cap` | 4001 | 30000 | pass |
| 20 | `gross_exposure` | 4001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 1 | pass |
| 22 | `open_risk` | 201 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 16455 | pass |
| 24 | `spread_wide` | 5 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -365 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| allocation | `binding` = slots, `kelly_scale` = 1, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1864, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | `binding` = slots, `kelly_scale` = 1, `notional` = 0, `qty` = 0, `qty_by_bucket` = 264, `qty_by_cash` = 1864, `qty_by_liquidity` = 10604, `qty_by_position_cap` = 195, `qty_by_risk` = 1753, `risk` = 0, `strategy` = range_break_long, `symbol` = 3 | pass | the first allocation of the range_break_long plan on symbol 3: all bounds, slots binds |

**Why:** When max_open_positions is reached the plan gets qty 0 with binding Slots.

<!-- case:sizing.slots end -->

<!-- case:sizing.zero begin -->
### `sizing.zero`

**Nothing can be sized when the loss per share is not positive or there is no reference price: binding Zero**

**Shows:** [docs/09-portfolio-and-risk.md#41-size-of-one-plan](../09-portfolio-and-risk.md#41-size-of-one-plan) · **Level:** unit · **Case file:** `cases/sizing/zero.toml`

**Why a unit case:** Every plan the playbooks build has a positive R per share and a limit or stop-limit entry with its own price, so the kernel never asks the sizer to size a plan with no loss or no reference price. The unit function sizes a sample plan three ways.

**Setup:** A $100,000 flat account; the sample plan of artha-core (symbol 1, stop-limit entry with trigger $10.60 and limit $10.65, stop $10.20); adv20 1,000,000 and 2,000 shares a minute.

```bash
artha case run sizing.zero    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "binding": "position_cap",
    "qty": 943,
    "qty_by_bucket": 2133,
    "qty_by_cash": 9387,
    "qty_by_liquidity": 2000,
    "qty_by_position_cap": 943,
    "qty_by_risk": 1190,
    "step": "normal"
  },
  {
    "binding": "zero",
    "qty": 0,
    "qty_by_bucket": 0,
    "qty_by_cash": 0,
    "qty_by_liquidity": 0,
    "qty_by_position_cap": 0,
    "qty_by_risk": 0,
    "step": "no loss"
  },
  {
    "binding": "zero",
    "qty": 0,
    "qty_by_bucket": 0,
    "qty_by_cash": 0,
    "qty_by_liquidity": 0,
    "qty_by_position_cap": 0,
    "qty_by_risk": 0,
    "step": "no price"
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `binding` = position_cap, `qty` = 943, `step` = normal | `binding` = position_cap, `qty` = 943, `step` = normal | pass | the sample plan (stop-limit entry, trigger $10.60, R per share $0.40) sizes normally |
| unit (unit) | `binding` = zero, `qty` = 0, `step` = no loss | `binding` = zero, `qty` = 0, `step` = no loss | pass | with r_per_share and the cost estimate at 0 the loss is 0: binding Zero |
| unit (unit) | `binding` = zero, `qty` = 0, `step` = no price | `binding` = zero, `qty` = 0, `step` = no price | pass | a market entry with no ask has no reference price: binding Zero |

**Why:** loss = r_per_share + est_cost_per_share must be positive and E must exist; otherwise every bound is zero and the binding is Zero.

<!-- case:sizing.zero end -->

