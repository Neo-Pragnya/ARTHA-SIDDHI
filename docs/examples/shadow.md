# Cases: shadow plans

A setup that is well formed (common rules 1–6 pass) but fails the edge rule or the cap per scan is not thrown away. It is kept as a **shadow plan** ([08 §3.1](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in)). The shadow tracker follows it and resolves it like any other plan (target, stop or timeout), and its outcome enters the calibration set. It is never sized, gated or turned into an order. Without shadow plans, calibration would only ever see the setups that passed the edge rule, and the map would have no support below the edge floor.

The rules that keep shadow plans from inflating the case count:

- one tracked case per (strategy, symbol): no new shadow plan while one is live;
- a real plan supersedes a live shadow plan that has not entered, but one that has entered runs on to its resolution;
- `shadow_cooldown_min` (30) after a shadow plan resolves;
- `max_shadow_per_scan` (12), highest `p_raw` first, and `max_live_shadow` (400) in total.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:shadow.cooldown begin -->
### `shadow.cooldown`

**After a shadow plan resolves, no new shadow plan for that strategy and symbol for shadow_cooldown_min**

**Shows:** [docs/08-strategies-and-plans.md#31-shadow-plans-and-burn-in](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) · **Level:** run · **Case file:** `cases/shadow/cooldown.toml`

**Setup:** Seed 3, a 30-symbol universe, the default configuration (no preset) with range_revert_long enabled, two burn-in sessions and one reported session (dev seed). The control run sets shadow_cooldown_min to 0.

```bash
artha case run shadow.cooldown    # the expectations, pass or fail, and the output hash
artha case run shadow.cooldown --dump burn_in    # the rows behind them, as JSON lines
artha case run shadow.cooldown --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0003 (>= 0.35: fail); day_type.p_spike_fade = 0.9996 (<= 0.35: fail); 8 times, the last at day 0 10:25
- day 0 10:00 — plan 11 `orb_long` (shadow): entry stop_limit 414, stop 411.01, target 420.04, R/share 3.01, P(target) 0.3768 (uncalibrated), E[R net, lo] -0.3499; final status shadow
- day 0 10:00 — abstention `costs_exceed_edge` of `orb_long` on symbol 27 — failed: outcome.exp_r_net_lo = -0.3499 (>= 0.05: fail); 4 times, the last at day 0 10:15
- day 0 10:10 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.4453 (>= 1.5: fail); day_type.p_trend_up = 0.2822 (>= 0.35: fail); 3 times, the last at day 0 10:20
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 27 — failed: day_type.p_trend_up = 0.3434 (>= 0.35: fail); day_type.p_spike_fade = 0.5383 (<= 0.35: fail)
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.2565 (>= 0.35: fail); 2 times, the last at day 0 10:25
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 27 — failed: day_type.p_spike_fade = 0.5109 (<= 0.35: fail)
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 7 — failed: intraday.rvol_tod = 1.2538 (>= 1.5: fail); day_type.p_trend_up = 0.2745 (>= 0.35: fail)
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.3586 (>= 1.5: fail)
- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 1.0775 (in [0, 0.8]: fail); 4 times, the last at day 0 11:20
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0126 (>= 0.4: fail); intraday.vwap_dist_atr = 4.9754 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0073 (in [0.25, 0.6]: fail); 10 times, the last at day 0 14:35
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.1142 (>= 0.4: fail); intraday.vwap_dist_atr = 4.7399 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.001 (in [0.25, 0.6]: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.1937 (>= 0.4: fail); intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.4529 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail)
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2235 (>= 0.4: fail); intraday.vwap_dist_atr = 4.6225 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0497 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 0 11:00
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.1307 (in [0, 0.8]: fail)
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.1657 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.5006 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 8 times, the last at day 0 11:15
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0278 (>= 0.4: fail); intraday.vwap_dist_atr = 5.6899 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0468 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 7 times, the last at day 0 14:40
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.higher_lows = 0 (>= 1: fail)
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.3575 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0061 (in [0.25, 0.6]: fail); 10 times, the last at day 0 14:55
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.196 (>= 0.4: fail); intraday.lod_age_min = 15 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.5288 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail)
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8013 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.101 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.003 (> 0: fail); 2 times, the last at day 0 14:35
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.3064 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.4073 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail); 6 times, the last at day 0 11:25
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.2028 (in [0, 0.8]: fail)
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.4876 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail)
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.5022 (in [0, 0.8]: fail); 6 times, the last at day 0 11:25
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.vwap_dist_atr = 1.2578 (in [0, 0.8]: fail); intraday.vwap_cross_count = 7 (<= 3: fail)
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.3884 (in [0, 0.8]: fail)
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.363 (in [0, 0.8]: fail); 2 times, the last at day 0 11:25
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.2076 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_cross_count = 5 (<= 3: fail); 2 times, the last at day 0 11:25
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6226 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.1416 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:25
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.5206 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.vwap_dist_atr = 4.8562 (in [0, 0.8]: fail)
- day 0 11:30 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: day_type.p_range = 0.4897 (>= 0.55: fail); intraday.adx_5m = 35.3295 (< 18: fail); intraday.range_pos = 0.2883 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.184 (>= 4: fail); 4 times, the last at day 0 11:45
- day 0 11:30 — abstention `no_setup` of `range_revert_long` on symbol 21 — failed: intraday.adx_5m = 23.4339 (< 18: fail); plan.vwap_room_cost_multiple = 3.4618 (>= 4: fail); 20 times, the last at day 0 13:20
- day 0 11:35 — abstention `no_setup` of `range_revert_long` on symbol 21 — failed: intraday.adx_5m = 23.9262 (< 18: fail); 4 times, the last at day 0 13:25
- day 0 11:55 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 45.5202 (< 18: fail); intraday.range_pos = 0.2961 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.6421 (>= 4: fail)
- day 0 12:00 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 42.9043 (< 18: fail); 4 times, the last at day 0 12:35
- day 0 12:05 — abstention `no_setup` of `range_revert_long` on symbol 16 — failed: intraday.range_pos = 0.2778 (<= 0.2: fail); plan.vwap_room_cost_multiple = 0.6252 (>= 4: fail)
- day 0 12:05 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 40.4752 (< 18: fail); intraday.range_pos = 0.2017 (<= 0.2: fail)
- … and 80 more steps of the same kind (`--dump` prints every row).

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| burn_in | `entered` = 7, `plans` = 10, `resolved` = 10 | `entered` = 7, `plans` = 10, `resolved` = 10 | pass | the burn-in's shadow plans with the default 30-minute cool-down |
| burn_in (control) | `entered` = 10, `plans` = 14, `resolved` = 14 | `entered` = 10, `plans` = 14, `resolved` = 14 | pass | with shadow_cooldown_min = 0 more are made: a resolved case is followed at once by the next one on the same symbol |

**Why:** The cool-down and the one-case rule keep near-duplicate cases from inflating the calibration's n.

**Try changing:** the control run is this case with `strategies.range_revert_long.enabled` = true, `strategies.shadow_cooldown_min` = 0 (its `[control]` table). The rows marked (control) above are its results; `artha case run shadow.cooldown --dump <kind> --control` prints its rows.

<!-- case:shadow.cooldown end -->

<!-- case:shadow.entered_then_real begin -->
### `shadow.entered_then_real`

**A shadow plan that has entered does not block a real plan, and runs on to its resolution**

**Shows:** [docs/08-strategies-and-plans.md#31-shadow-plans-and-burn-in](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) · **Level:** run · **Case file:** `cases/shadow/entered_then_real.toml`

**Setup:** A natural run: seed 2, a 20-symbol universe, 2 session(s), the exercise preset with range_revert_long enabled (dev seed). The case follows range_revert_long on symbol 1 on session 2.

```bash
artha case run shadow.entered_then_real    # the expectations, pass or fail, and the output hash
artha case run shadow.entered_then_real --dump plan --symbol 1    # the rows behind them, as JSON lines
artha case run shadow.entered_then_real --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 1 — failed: day_type.p_plunge_recover = 0.1186 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.6184 (in [0, 0.8]: fail); 6 times, the last at day 0 10:55
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 1 — failed: day_type.p_plunge_recover = 0.1322 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.0275 (in [0, 0.8]: fail); intraday.vwap_cross_count = 5 (<= 3: fail); 3 times, the last at day 0 11:15
- day 0 11:05 — abstention `no_setup` of `plunge_reclaim_long` on symbol 1 — failed: day_type.p_plunge_recover = 0.1573 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_cross_count = 6 (<= 3: fail); 3 times, the last at day 0 11:25
- day 1 11:40 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: intraday.range_pos = 0.2695 (<= 0.2: fail); plan.vwap_room_cost_multiple = 0.7558 (>= 4: fail); 2 times, the last at day 1 12:05
- day 1 11:45 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: plan.vwap_room_cost_multiple = 3.6488 (>= 4: fail)
- day 1 11:50 — plan 2 `range_revert_long` (shadow): entry limit 93.3, stop 93.1, target 93.71, R/share 0.2, P(target) 0.3284 (uncalibrated), E[R net, lo] -1.0785; final status shadow
- day 1 11:50 — abstention `costs_exceed_edge` of `range_revert_long` on symbol 1 — failed: outcome.exp_r_net_lo = -1.0785 (>= -1: fail)
- day 1 11:55 — plan 3 `range_revert_long` (real): entry limit 93.35, stop 93.1, target 93.7, R/share 0.25, P(target) 0.4192 (uncalibrated), E[R net, lo] -0.8357; final status expired
- day 1 11:55 — sizing of plan 3: qty 96 = the smallest of risk 743, cash 1065, position cap 107, liquidity 19638, bucket 96 (Kelly scale 1); binding bound bucket
- day 1 11:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 1 11:55 — order 1 (entry) buy limit at 93.35 × 96: new → expired (plan expiry)
- day 1 11:55 — order 2 (stop_loss) sell stop at 93.1 × 96: held → cancelled (parent expired)
- day 1 11:55 — order 3 (take_profit) sell limit at 93.7 × 96: held → cancelled (parent expired)
- day 1 14:05 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.4909 (>= 0.5: fail); day_type.p_trend_up = 0.1561 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.3579 (>= -0.3: fail)
- day 1 14:10 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: day_type.p_trend_up = 0.1557 (>= 0.35: fail)
- day 1 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.6046 (>= 0.8: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.1699 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9768 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1111 (in [0.25, 0.6]: fail); 2 times, the last at day 1 14:20

**Every check of risk decision 1** (approved, day 1 11:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 93.35 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 96 | 0 | pass |
| 14 | `invalid_stop` | 25 | 3 | pass |
| 15 | `insufficient_cash` | 9006.408 | 100000 | pass |
| 16 | `bucket_envelope` | 9006.408 | 9090.9091 | pass |
| 17 | `position_cap` | 8961.6 | 10000 | pass |
| 18 | `symbol_concentration` | 8961.6 | 10000 | pass |
| 19 | `sector_cap` | 8961.6 | 30000 | pass |
| 20 | `gross_exposure` | 8961.6 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 32.2961 | 2000 | pass |
| 23 | `liquidity_cap` | 96 | 46412 | pass |
| 24 | `spread_wide` | 3.2135 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -225 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 1, `id` = 2, `minute` = 140, `shadow` = true, `shadow_reason` = costs_exceed_edge, `statuses` = [shadow], `strategy` = range_revert_long, `symbol` = 1 | `day_offset` = 1, `id` = 2, `minute` = 140, `shadow` = true, `shadow_reason` = costs_exceed_edge, `statuses` = [shadow], `strategy` = range_revert_long, `symbol` = 1 | pass | the shadow plan made at 11:50 on session 2 |
| resolution | `entered` = 2025-01-03T16:51:00.000Z, `minute` = 160, `outcome` = target, `plan` = 2, `r` = 2.05 | `entered` = 2025-01-03T16:51:00.000Z, `minute` = 160, `outcome` = target, `plan` = 2, `r` = 2.05 | pass | it entered and is resolved at 12:10, not superseded |
| plan | `id` = 3, `minute` = 145, `shadow` = false, `statuses` = [proposed, sized, approved, working, expired], `strategy` = range_revert_long, `symbol` = 1 | `id` = 3, `minute` = 145, `shadow` = false, `statuses` = [proposed, sized, approved, working, expired], `strategy` = range_revert_long, `symbol` = 1 | pass | a real plan from the same strategy on the same symbol is made at 11:55, while the shadow plan is live |

**Why:** A real plan supersedes a live shadow plan from the same strategy and symbol only if the shadow plan has not entered; one that has entered runs on to its resolution and does not block the real plan.

<!-- case:shadow.entered_then_real end -->

<!-- case:shadow.made_and_resolved begin -->
### `shadow.made_and_resolved`

**A setup that fails only the edge rule is kept as a shadow plan and resolved like any other**

**Shows:** [docs/08-strategies-and-plans.md#31-shadow-plans-and-burn-in](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) · **Level:** run · **Case file:** `cases/shadow/made_and_resolved.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, 1 session(s), burn-in 0, the default configuration (no preset) with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 8.

```bash
artha case run shadow.made_and_resolved    # the expectations, pass or fail, and the output hash
artha case run shadow.made_and_resolved --dump plan --symbol 8    # the rows behind them, as JSON lines
artha case run shadow.made_and_resolved --keep    # store the run so the console can open it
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
| plan | `entry` = {limit: 314.19, trigger: 314.1, type: stop_limit}, `id` = 1, `minute` = 45, `shadow_reason` = negative_edge, `status` = shadow, `stop_px` = 313.28, `strategy` = orb_long, `symbol` = 8, `target_px` = 315.74 | `entry` = {limit: 314.19, trigger: 314.1, type: stop_limit}, `id` = 1, `minute` = 45, `shadow_reason` = negative_edge, `status` = shadow, `stop_px` = 313.28, `strategy` = orb_long, `symbol` = 8, `target_px` = 315.74 | pass | the plan is emitted with status shadow and shadow_reason negative_edge |
| abstention | `code` = negative_edge, `minute` = 45, `plan` = 1, `strategy` = orb_long, `symbol` = 8 | `code` = negative_edge, `minute` = 45, `plan` = 1, `strategy` = orb_long, `symbol` = 8 | pass | the NegativeEdge abstention names the shadow plan |
| resolution | `entered` = {absent: true}, `outcome` = not_entered, `plan` = 1, `r` = 0, `resolved` = 2025-01-02T15:35:00.000Z, `shadow_reason` = negative_edge | `entered` = –, `outcome` = not_entered, `plan` = 1, `r` = 0, `resolved` = 2025-01-02T15:35:00.000Z, `shadow_reason` = negative_edge | pass | the shadow tracker resolves it: entered or not, and its outcome in R |
| order | `plan` = 1, rows: 0 | no order row with plan=1 (0 order rows in the run), rows: 0 | pass | no order is ever created for a shadow plan |

**Why:** A well-formed setup that fails row 7 (edge) or row 8 (cap per scan) is kept as a shadow plan: never sized, sent to the gate or turned into an order, but followed by the shadow tracker and resolved, so that calibration sees the whole range of p_raw.

<!-- case:shadow.made_and_resolved end -->

<!-- case:shadow.max_live_shadow begin -->
### `shadow.max_live_shadow`

**Above max_live_shadow no new shadow plan is made**

**Shows:** [docs/08-strategies-and-plans.md#31-shadow-plans-and-burn-in](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) · **Level:** run · **Case file:** `cases/shadow/max_live_shadow.toml`

**Setup:** Seed 3, a 30-symbol universe, the default configuration (no preset) with range_revert_long enabled, two burn-in sessions and one reported session (dev seed). max_live_shadow is 1; the control run keeps the default 400.

```bash
artha case run shadow.max_live_shadow    # the expectations, pass or fail, and the output hash
artha case run shadow.max_live_shadow --dump burn_in    # the rows behind them, as JSON lines
artha case run shadow.max_live_shadow --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0003 (>= 0.35: fail); day_type.p_spike_fade = 0.9996 (<= 0.35: fail); 8 times, the last at day 0 10:25
- day 0 10:00 — plan 8 `orb_long` (shadow): entry stop_limit 414, stop 411.01, target 420.04, R/share 3.01, P(target) 0.3573 (uncalibrated), E[R net, lo] -0.4098; final status shadow
- day 0 10:00 — abstention `costs_exceed_edge` of `orb_long` on symbol 27 — failed: outcome.exp_r_net_lo = -0.4098 (>= 0.05: fail); 4 times, the last at day 0 10:15
- day 0 10:10 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.4453 (>= 1.5: fail); day_type.p_trend_up = 0.2822 (>= 0.35: fail); 3 times, the last at day 0 10:20
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 27 — failed: day_type.p_trend_up = 0.3434 (>= 0.35: fail); day_type.p_spike_fade = 0.5383 (<= 0.35: fail)
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.2565 (>= 0.35: fail); 2 times, the last at day 0 10:25
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 27 — failed: day_type.p_spike_fade = 0.5109 (<= 0.35: fail)
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 7 — failed: intraday.rvol_tod = 1.2538 (>= 1.5: fail); day_type.p_trend_up = 0.2745 (>= 0.35: fail)
- day 0 10:25 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.3586 (>= 1.5: fail)
- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 1.0775 (in [0, 0.8]: fail); 4 times, the last at day 0 11:20
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0126 (>= 0.4: fail); intraday.vwap_dist_atr = 4.9754 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0073 (in [0.25, 0.6]: fail); 10 times, the last at day 0 14:35
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.1142 (>= 0.4: fail); intraday.vwap_dist_atr = 4.7399 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.001 (in [0.25, 0.6]: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.1937 (>= 0.4: fail); intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.4529 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail)
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2235 (>= 0.4: fail); intraday.vwap_dist_atr = 4.6225 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0497 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 4 times, the last at day 0 11:00
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.1307 (in [0, 0.8]: fail)
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.1657 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.5006 (in [0, 0.8]: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 8 times, the last at day 0 11:15
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0278 (>= 0.4: fail); intraday.vwap_dist_atr = 5.6899 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0468 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 7 times, the last at day 0 14:40
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.higher_lows = 0 (>= 1: fail)
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.3575 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0061 (in [0.25, 0.6]: fail); 10 times, the last at day 0 14:55
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.196 (>= 0.4: fail); intraday.lod_age_min = 15 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.5288 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail)
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 27 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8013 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.101 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.003 (> 0: fail); 2 times, the last at day 0 14:35
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: day_type.p_plunge_recover = 0.3064 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.4073 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail); 6 times, the last at day 0 11:25
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.2028 (in [0, 0.8]: fail)
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 13 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.4876 (in [0, 0.8]: fail); intraday.vwap_cross_count = 6 (<= 3: fail)
- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 26 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.5022 (in [0, 0.8]: fail); 6 times, the last at day 0 11:25
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 25 — failed: intraday.vwap_dist_atr = 1.2578 (in [0, 0.8]: fail); intraday.vwap_cross_count = 7 (<= 3: fail)
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.3884 (in [0, 0.8]: fail)
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 19 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.363 (in [0, 0.8]: fail); 2 times, the last at day 0 11:25
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 9 — failed: day_type.p_plunge_recover = 0.2076 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_cross_count = 5 (<= 3: fail); 2 times, the last at day 0 11:25
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6226 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.1416 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:25
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -4.5206 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.vwap_dist_atr = 4.8562 (in [0, 0.8]: fail)
- day 0 11:30 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: day_type.p_range = 0.4897 (>= 0.55: fail); intraday.adx_5m = 35.3295 (< 18: fail); intraday.range_pos = 0.2883 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.184 (>= 4: fail); 4 times, the last at day 0 11:45
- day 0 11:30 — abstention `no_setup` of `range_revert_long` on symbol 21 — failed: intraday.adx_5m = 23.4339 (< 18: fail); plan.vwap_room_cost_multiple = 3.4618 (>= 4: fail); 20 times, the last at day 0 13:20
- day 0 11:35 — abstention `no_setup` of `range_revert_long` on symbol 21 — failed: intraday.adx_5m = 23.9262 (< 18: fail); 4 times, the last at day 0 13:25
- day 0 11:55 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 45.5202 (< 18: fail); intraday.range_pos = 0.2961 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.6421 (>= 4: fail)
- day 0 12:00 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 42.9043 (< 18: fail); 4 times, the last at day 0 12:35
- day 0 12:05 — abstention `no_setup` of `range_revert_long` on symbol 16 — failed: intraday.range_pos = 0.2778 (<= 0.2: fail); plan.vwap_room_cost_multiple = 0.6252 (>= 4: fail)
- day 0 12:05 — abstention `no_setup` of `range_revert_long` on symbol 22 — failed: intraday.adx_5m = 40.4752 (< 18: fail); intraday.range_pos = 0.2017 (<= 0.2: fail)
- … and 80 more steps of the same kind (`--dump` prints every row).

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| burn_in | `entered` = 6, `plans` = 7, `resolved` = 7 | `entered` = 6, `plans` = 7, `resolved` = 7 | pass | with max_live_shadow = 1 the burn-in makes fewer shadow plans: one live at a time |
| burn_in (control) | `entered` = 7, `plans` = 10, `resolved` = 10 | `entered` = 7, `plans` = 10, `resolved` = 10 | pass | with the default 400 |

**Why:** max_live_shadow caps the live shadow plans in total; above it no new ones are made. It applies during burn-in too, where every well-formed setup would otherwise become a shadow plan.

**Try changing:** the control run is this case with `strategies.max_live_shadow` = 400 (its `[control]` table). The rows marked (control) above are its results; `artha case run shadow.max_live_shadow --dump <kind> --control` prints its rows.

<!-- case:shadow.max_live_shadow end -->

