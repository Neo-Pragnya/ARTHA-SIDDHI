# Cases: the playbooks

Six playbooks propose trades, each in its own time bucket ([08 §4](../08-strategies-and-plans.md#4-playbooks)). A playbook's setup is a list of conditions on features and on the day-type posterior. When they all hold, it proposes a plan with an entry, a stop, a target, a time stop and an expiry. The kernel then applies the common rules ([08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal)), sizes the plan, sends it through the risk gate and manages the position ([08 §5](../08-strategies-and-plans.md#5-position-management)).

For each playbook this page has:

- **target, stop, time stop**: the setup forms, the plan is entered, and it ends at each of its exits;
- **expired**: proposed, never entered, and expired;
- **session_end**: closed at flat_by. This applies to `range_break_long` and `power_hour_long`, which have no time stop before 15:50, and to a late `vwap_pullback_long` entry;
- **invalidated**: closed at a 5-minute close when its invalidation rule fires ([08 §4.7](../08-strategies-and-plans.md#47-stateless-readings-of-the-invalidation-rules));
- **cond_\***: one case per setup condition. The setup nearly forms and exactly that condition fails, so the `no_setup` abstention names it and only it.

Most price paths here are scripted with noise found by a search over development-seed paths, so the setup really forms from the features rather than being forced. Members no case could reach are listed with the reason in the [catalogue](catalogue.md#members-without-a-case-15). They include vwap_pullback_long's target, stop, time stop and invalidation, and three other invalidations.

Every plan step lists the plan's own numbers: entry kind and price, stop, target, R per share, P(target) with its calibration status, and `E[R net, lo]`, the lower expected net R that the edge rule and sizing both use.

**Try it yourself** (each edit was run when this page was written):

- `playbook.range_break_target` with `strategies.range_break_long.target_r = 3.0`: the target moves to 51.49 and the trade still reaches it, for +2.87 R instead of +1.87 R.
- `playbook.orb_target` with `strategies.orb_long.target_r = 4.0`: the further target makes the plan's lower expected net R −1.16, below even the exercise preset's floor of −1. The setup becomes a shadow plan with `costs_exceed_edge`, the later plans expire, and there is no trade.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:playbook.orb_cond_gap_sigma begin -->
### `playbook.orb_cond_gap_sigma`

**orb_long: the setup nearly forms but the opening-gap limit fails**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_cond_gap_sigma.toml`

**Setup:** A natural session: seed 20, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 9 at 10:20.

```bash
artha case run playbook.orb_cond_gap_sigma    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_cond_gap_sigma --dump abstention --symbol 9    # the rows behind them, as JSON lines
artha case run playbook.orb_cond_gap_sigma --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 9 — failed: intraday.gap_sigma = 4.1307 (<= 3: fail); 2 times, the last at day 0 10:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 9 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 6.604 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0903 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 2 times, the last at day 0 14:10
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 9 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 7.1426 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0417 (in [0.25, 0.6]: fail); 3 times, the last at day 0 14:20
- day 0 14:10 — abstention `no_setup` of `range_break_long` on symbol 9 — failed: intraday.range_30m_atr = 2.026 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.974 (>= -0.3: fail)
- day 0 14:15 — abstention `no_setup` of `range_break_long` on symbol 9 — failed: intraday.last_vs_high_30m_atr = -0.6518 (>= -0.3: fail)
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 123.83, stop 123.49, target 124.54, R/share 0.35, P(target) 0.4099 (uncalibrated), E[R net, lo] -0.6304; final status closed
- day 0 14:20 — sizing of plan 1: qty 31 = the smallest of risk 535, cash 725, position cap 80, liquidity 22711, bucket 31 (Kelly scale 1); binding bound bucket
- day 0 14:20 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 4 (entry) buy stop_limit (stop 123.84, limit 123.87) × 31: new → filled
- day 0 14:20 — order 5 (stop_loss) sell stop at 123.49 × 0: held → new → cancelled (oco)
- day 0 14:20 — order 6 (take_profit) sell limit at 124.54 × 31: held → new → filled
- day 0 14:23 — fill of order 4 (entry): buy × 31 at 123.87 (reference 123.83, slippage 3.2302 bp, fees 0)
- day 0 14:23 — ledger `release`: reserved -3839.97; balances after: settled 90364.34, unsettled 0, reserved 0
- day 0 14:23 — ledger `buy`: settled -3839.97; balances after: settled 86524.37, unsettled 0, reserved 0
- day 0 15:50 — fill of order 6 (take_profit): sell × 31 at 124.54 (reference 124.54, slippage 0 bp, fees 0.1125)
- day 0 15:50 — ledger `sell`: unsettled 3860.6275, settles on 2025-01-03; balances after: settled 86524.37, unsettled 13551.495, reserved 0
- day 0 15:50 — trade closed by target: 31 shares, entry 123.87, exit 124.54, net 20.6575, R 1.9039

**Every check of risk decision 2** (approved, day 0 14:20, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 123.84 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 31 | 0 | pass |
| 14 | `invalid_stop` | 35 | 3 | pass |
| 15 | `insufficient_cash` | 3858.2352 | 90364.15 | pass |
| 16 | `bucket_envelope` | 13494.0852 | 13636.3636 | pass |
| 17 | `position_cap` | 3839.04 | 10000 | pass |
| 18 | `symbol_concentration` | 3839.04 | 10000 | pass |
| 19 | `sector_cap` | 3839.04 | 30000 | pass |
| 20 | `gross_exposure` | 13474.89 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 48.0968 | 2000 | pass |
| 23 | `liquidity_cap` | 31 | 22711 | pass |
| 24 | `spread_wide` | 3.2302 | 25 | pass |
| 25 | `order_rate` | 1 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -70 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.gap_sigma.missing` = false, `evidence.intraday.gap_sigma.norm` = {absent: true}, `evidence.intraday.gap_sigma.note` = <= 3: fail, `evidence.intraday.gap_sigma.value` = 4.1307, `evidence.intraday.gap_sigma.weight` = 0, `failed` = [intraday.gap_sigma], `minute` = 50, `strategy` = orb_long, `symbol` = 9 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.gap_sigma.missing` = false, `evidence.intraday.gap_sigma.norm` = –, `evidence.intraday.gap_sigma.note` = <= 3: fail, `evidence.intraday.gap_sigma.value` = 4.1307, `evidence.intraday.gap_sigma.weight` = 0, `failed` = [intraday.gap_sigma], `minute` = 50, `strategy` = orb_long, `symbol` = 9 | pass | Every other forming and setup condition of orb_long passes; intraday.gap_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of orb_long passes; intraday.gap_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.orb_cond_gap_sigma end -->

<!-- case:playbook.orb_cond_p_spike_fade begin -->
### `playbook.orb_cond_p_spike_fade`

**orb_long: the setup nearly forms but the spike-and-fade ceiling fails**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_cond_p_spike_fade.toml`

**Setup:** A natural session: seed 13, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 16 at 09:55.

```bash
artha case run playbook.orb_cond_p_spike_fade    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_cond_p_spike_fade --dump abstention --symbol 16    # the rows behind them, as JSON lines
artha case run playbook.orb_cond_p_spike_fade --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — plan 2 `orb_long` (shadow): entry stop_limit 24.45, stop 24.39, target 24.6, R/share 0.07, P(target) 0.3635 (uncalibrated), E[R net, lo] -1.2251; final status shadow
- day 0 09:45 — abstention `costs_exceed_edge` of `orb_long` on symbol 16 — failed: outcome.exp_r_net_lo = -1.2251 (>= -1: fail); 2 times, the last at day 0 10:20
- day 0 09:55 — abstention `no_setup` of `orb_long` on symbol 16 — failed: day_type.p_spike_fade = 0.423 (<= 0.35: fail)
- day 0 10:00 — plan 4 `orb_long` (real): entry stop_limit 24.65, stop 24.39, target 24.6, R/share 0.07, P(target) 0.4678 (uncalibrated), E[R net, lo] -0.8691; final status expired
- day 0 10:00 — sizing of plan 4: qty 111 = the smallest of risk 2096, cash 3255, position cap 408, liquidity 14585, bucket 111 (Kelly scale 1); binding bound bucket
- day 0 10:00 — risk decision 3 on a plan subject: approved, all 27 checks passed
- day 0 10:00 — order 7 (entry) buy stop_limit (stop 24.46, limit 24.47) × 111: new → expired (plan expiry)
- day 0 10:00 — order 8 (stop_loss) sell stop at 24.39 × 111: held → cancelled (parent expired)
- day 0 10:00 — order 9 (take_profit) sell limit at 24.6 × 111: held → cancelled (parent expired)
- day 0 10:25 — plan 6 `orb_long` (real): entry stop_limit 24.81, stop 24.39, target 24.6, R/share 0.07, P(target) 0.4375 (uncalibrated), E[R net, lo] -0.9512; final status expired
- day 0 10:25 — sizing of plan 6: qty 113 = the smallest of risk 2109, cash 3256, position cap 408, liquidity 14585, bucket 113 (Kelly scale 1); binding bound bucket
- day 0 10:25 — risk decision 5 on a plan subject: approved, all 27 checks passed
- day 0 10:25 — order 13 (entry) buy stop_limit (stop 24.46, limit 24.47) × 113: new → expired (plan expiry)
- day 0 10:25 — order 14 (stop_loss) sell stop at 24.39 × 113: held → cancelled (parent expired)
- day 0 10:25 — order 15 (take_profit) sell limit at 24.6 × 113: held → cancelled (parent expired)
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.4789 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 7 times, the last at day 0 11:20
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.416 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 4 times, the last at day 0 11:25
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3921 (>= 0.4: fail); intraday.vwap_dist_atr = 3.2149 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2105 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0012 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.vwap_dist_atr = 9.1721 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 5 times, the last at day 0 14:50
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.vwap_dist_atr = 10.169 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0185 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 7 times, the last at day 0 14:55
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 16 — failed: intraday.range_30m_atr = 2.4425 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.8723 (>= -0.3: fail); 5 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 16 — failed: intraday.efficiency_30m = 0.1064 (>= 0.4: fail); 9 times, the last at day 0 15:40

**Every check of risk decision 3** (approved, day 0 10:00, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0002 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0003 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 24.46 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 111 | 0 | pass |
| 14 | `invalid_stop` | 7 | 3 | pass |
| 15 | `insufficient_cash` | 2728.6353 | 80024.5 | pass |
| 16 | `bucket_envelope` | 22704.1353 | 22727.2727 | pass |
| 17 | `position_cap` | 2715.06 | 10000 | pass |
| 18 | `symbol_concentration` | 2715.06 | 10001.855 | pass |
| 19 | `sector_cap` | 2715.06 | 30005.565 | pass |
| 20 | `gross_exposure` | 22709.11 | 70012.985 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 112.992 | 2000.371 | pass |
| 23 | `liquidity_cap` | 111 | 14585 | pass |
| 24 | `spread_wide` | 8.1136 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -330 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_spike_fade.missing` = false, `evidence.day_type.p_spike_fade.norm` = {absent: true}, `evidence.day_type.p_spike_fade.note` = <= 0.35: fail, `evidence.day_type.p_spike_fade.value` = 0.423, `evidence.day_type.p_spike_fade.weight` = 0, `failed` = [day_type.p_spike_fade], `minute` = 25, `strategy` = orb_long, `symbol` = 16 | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_spike_fade.missing` = false, `evidence.day_type.p_spike_fade.norm` = –, `evidence.day_type.p_spike_fade.note` = <= 0.35: fail, `evidence.day_type.p_spike_fade.value` = 0.423, `evidence.day_type.p_spike_fade.weight` = 0, `failed` = [day_type.p_spike_fade], `minute` = 25, `strategy` = orb_long, `symbol` = 16 | pass | Every other forming and setup condition of orb_long passes; day_type.p_spike_fade fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of orb_long passes; day_type.p_spike_fade fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.orb_cond_p_spike_fade end -->

<!-- case:playbook.orb_cond_p_trend_up begin -->
### `playbook.orb_cond_p_trend_up`

**orb_long: the setup nearly forms but the trend-up day-type probability fails**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_cond_p_trend_up.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 8 at 10:05.

```bash
artha case run playbook.orb_cond_p_trend_up    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_cond_p_trend_up --dump abstention --symbol 8    # the rows behind them, as JSON lines
artha case run playbook.orb_cond_p_trend_up --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 8 — failed: day_type.p_trend_up = 0.3295 (>= 0.35: fail); 2 times, the last at day 0 10:10
- day 0 10:15 — plan 1 `orb_long` (real): entry stop_limit 314.64, stop 313.28, target 315.74, R/share 0.82, P(target) 0.3594 (uncalibrated), E[R net, lo] -0.7216; final status expired
- day 0 10:15 — sizing of plan 1: qty 31 = the smallest of risk 250, cash 316, position cap 31, liquidity 69738, bucket 71 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 1 (entry) buy stop_limit (stop 314.1, limit 314.19) × 31: new → expired (plan expiry)
- day 0 10:15 — order 2 (stop_loss) sell stop at 313.28 × 31: held → cancelled (parent expired)
- day 0 10:15 — order 3 (take_profit) sell limit at 315.74 × 31: held → cancelled (parent expired)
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
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 8 — failed: intraday.efficiency_30m = 0.3814 (>= 0.4: fail)
- day 0 15:05 — plan 6 `power_hour_long` (real): entry limit 320.85, stop 319.92, target 322.27, R/share 0.94, P(target) 0.4202 (uncalibrated), E[R net, lo] -0.4993; final status closed
- day 0 15:05 — sizing of plan 6: qty 28 = the smallest of risk 221, cash 268, position cap 31, liquidity 44766, bucket 28 (Kelly scale 1); binding bound bucket
- day 0 15:05 — risk decision 6 on a plan subject: approved, all 27 checks passed
- day 0 15:05 — order 13 (entry) buy limit at 320.86 × 28: new → filled
- day 0 15:05 — order 14 (stop_loss) sell stop at 319.92 × 0: held → new → cancelled (oco)
- day 0 15:05 — order 15 (take_profit) sell limit at 322.27 × 28: held → new → filled
- day 0 15:06 — fill of order 13 (entry): buy × 28 at 320.86 (reference 320.85, slippage 0.3117 bp, fees 0)
- day 0 15:06 — ledger `release`: reserved -8984.08; balances after: settled 86684.7, unsettled 10055.8839, reserved 0
- day 0 15:06 — ledger `buy`: settled -8984.08; balances after: settled 77700.62, unsettled 10055.8839, reserved 0
- day 0 15:41 — fill of order 15 (take_profit): sell × 28 at 322.27 (reference 322.27, slippage 0 bp, fees 0.2555)
- day 0 15:41 — ledger `sell`: unsettled 9023.3045, settles on 2025-01-03; balances after: settled 77700.62, unsettled 22436.8136, reserved 0
- day 0 15:41 — trade closed by target: 28 shares, entry 320.86, exit 322.27, net 39.2245, R 1.4903

**Every check of risk decision 1** (approved, day 0 10:15, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 314.1 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 31 | 0 | pass |
| 14 | `invalid_stop` | 82 | 3 | pass |
| 15 | `insufficient_cash` | 9785.7855 | 100000 | pass |
| 16 | `bucket_envelope` | 9785.7855 | 22727.2727 | pass |
| 17 | `position_cap` | 9737.1 | 10000 | pass |
| 18 | `symbol_concentration` | 9737.1 | 10000 | pass |
| 19 | `sector_cap` | 9737.1 | 30000 | pass |
| 20 | `gross_exposure` | 9737.1 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 30.9681 | 2000 | pass |
| 23 | `liquidity_cap` | 31 | 69738 | pass |
| 24 | `spread_wide` | 1.9069 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -315 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = {absent: true}, `evidence.day_type.p_trend_up.note` = >= 0.35: fail, `evidence.day_type.p_trend_up.value` = 0.3295, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 35, `strategy` = orb_long, `symbol` = 8 | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = –, `evidence.day_type.p_trend_up.note` = >= 0.35: fail, `evidence.day_type.p_trend_up.value` = 0.3295, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 35, `strategy` = orb_long, `symbol` = 8 | pass | Every other forming and setup condition of orb_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of orb_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.orb_cond_p_trend_up end -->

<!-- case:playbook.orb_cond_rvol_tod begin -->
### `playbook.orb_cond_rvol_tod`

**orb_long: the setup nearly forms but relative volume for the time of day fails**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_cond_rvol_tod.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows orb_long on symbol 18 at 09:55.

```bash
artha case run playbook.orb_cond_rvol_tod    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_cond_rvol_tod --dump abstention --symbol 18    # the rows behind them, as JSON lines
artha case run playbook.orb_cond_rvol_tod --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — abstention `no_setup` of `orb_long` on symbol 18 — failed: intraday.rvol_tod = 1.4064 (>= 1.5: fail); 4 times, the last at day 0 10:10
- day 0 12:15 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: day_type.p_range = 0.4557 (>= 0.55: fail); intraday.adx_5m = 36.6529 (< 18: fail); intraday.range_pos = 0.205 (<= 0.2: fail); 5 times, the last at day 0 13:10
- day 0 13:15 — abstention `no_setup` of `range_revert_long` on symbol 18 — failed: day_type.p_range = 0.4911 (>= 0.55: fail); intraday.adx_5m = 22.4095 (< 18: fail); 3 times, the last at day 0 13:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = {absent: true}, `evidence.intraday.rvol_tod.note` = >= 1.5: fail, `evidence.intraday.rvol_tod.value` = 1.4064, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 25, `strategy` = orb_long, `symbol` = 18 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = –, `evidence.intraday.rvol_tod.note` = >= 1.5: fail, `evidence.intraday.rvol_tod.value` = 1.4064, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 25, `strategy` = orb_long, `symbol` = 18 | pass | Every other forming and setup condition of orb_long passes; intraday.rvol_tod fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of orb_long passes; intraday.rvol_tod fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.orb_cond_rvol_tod end -->

<!-- case:playbook.orb_expired begin -->
### `playbook.orb_expired`

**orb_long proposes a plan that is never entered and expires**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_expired.toml`

**Setup:** A natural session: seed 13, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 2.

```bash
artha case run playbook.orb_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_expired --dump plan --symbol 2    # the rows behind them, as JSON lines
artha case run playbook.orb_expired --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 2 — failed: day_type.p_trend_up = 0.3393 (>= 0.35: fail)
- day 0 09:50 — plan 3 `orb_long` (real): entry stop_limit 29.47, stop 29.31, target 29.61, R/share 0.1, P(target) 0.3662 (uncalibrated), E[R net, lo] -0.8224; final status expired
- day 0 09:50 — sizing of plan 3: qty 340 = the smallest of risk 1817, cash 3045, position cap 340, liquidity 66074, bucket 431 (Kelly scale 1); binding bound position_cap
- day 0 09:50 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 09:50 — order 4 (entry) buy stop_limit (stop 29.41, limit 29.43) × 340: new → expired (plan expiry)
- day 0 09:50 — order 5 (stop_loss) sell stop at 29.31 × 340: held → cancelled (parent expired)
- day 0 09:50 — order 6 (take_profit) sell limit at 29.61 × 340: held → cancelled (parent expired)
- day 0 10:10 — plan 5 `orb_long` (real): entry stop_limit 29.54, stop 29.31, target 29.61, R/share 0.1, P(target) 0.3748 (uncalibrated), E[R net, lo] -0.7916; final status closed
- day 0 10:10 — sizing of plan 5: qty 339 = the smallest of risk 1816, cash 2954, position cap 340, liquidity 66074, bucket 339 (Kelly scale 1); binding bound bucket
- day 0 10:10 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 10:10 — order 10 (entry) buy stop_limit (stop 29.41, limit 29.43) × 339: new → filled
- day 0 10:10 — order 11 (stop_loss) sell stop at 29.31 × 339: held → new → filled
- day 0 10:10 — order 12 (take_profit) sell limit at 29.61 × 339: held → new → cancelled (oco: stop triggered)
- day 0 10:16 — fill of order 10 (entry): buy × 339 at 29.43 (reference 29.54, slippage -37.2376 bp, fees 0)
- day 0 10:16 — ledger `release`: reserved -9976.77; balances after: settled 90030.7, unsettled 0, reserved 2716.17
- day 0 10:16 — ledger `buy`: settled -9976.77; balances after: settled 80053.93, unsettled 0, reserved 2716.17
- day 0 10:57 — fill of order 11 (stop_loss): sell × 339 at 29.3 (reference 29.31, slippage 3.4118 bp, fees 0.3324)
- day 0 10:57 — ledger `sell`: unsettled 9932.3676, settles on 2025-01-03; balances after: settled 80053.93, unsettled 19991.444, reserved 0
- day 0 10:57 — trade closed by stop: 339 shares, entry 29.43, exit 29.3, net -44.4024, R -1.3098
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.6917 (>= 0.8: fail); intraday.vwap_dist_atr = 3.7542 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0013 (> 0: fail); 2 times, the last at day 0 14:15
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 2 — failed: intraday.vwap_dist_atr = 4.7273 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0227 (in [0.25, 0.6]: fail); 8 times, the last at day 0 14:50
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 2 — failed: intraday.vwap_dist_atr = 4.6176 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.087 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0003 (> 0: fail); 2 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 2 — failed: intraday.efficiency_30m = 0.1034 (>= 0.4: fail); 2 times, the last at day 0 15:40
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.9693 (>= 1: fail); intraday.efficiency_30m = 0.0357 (>= 0.4: fail)
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.8746 (>= 1: fail); intraday.efficiency_30m = 0.1636 (>= 0.4: fail); intraday.range_pos = 0.7195 (>= 0.75: fail); day_type.p_trend_up = 0.4952 (>= 0.5: fail); 2 times, the last at day 0 15:15
- day 0 15:20 — abstention `no_setup` of `power_hour_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.9194 (>= 1: fail); intraday.efficiency_30m = 0.4 (>= 0.4: fail); intraday.range_pos = 0.7439 (>= 0.75: fail)

**Every check of risk decision 2** (approved, day 0 09:50, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 29.41 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 340 | 0 | pass |
| 14 | `invalid_stop` | 10 | 3 | pass |
| 15 | `insufficient_cash` | 10049.397 | 90028.05 | pass |
| 16 | `bucket_envelope` | 20021.347 | 22727.2727 | pass |
| 17 | `position_cap` | 9999.4 | 10000 | pass |
| 18 | `symbol_concentration` | 9999.4 | 10000 | pass |
| 19 | `sector_cap` | 9999.4 | 30000 | pass |
| 20 | `gross_exposure` | 19971.35 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 105.2913 | 2000 | pass |
| 23 | `liquidity_cap` | 340 | 66074 | pass |
| 24 | `spread_wide` | 6.7866 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 29.43, trigger: 29.41, type: stop_limit}, `id` = 3, `minute` = 20, `r_per_share` = 0.1, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 29.31, `strategy` = orb_long, `symbol` = 2, `target_px` = 29.61 | `day_offset` = 0, `entry` = {limit: 29.43, trigger: 29.41, type: stop_limit}, `id` = 3, `minute` = 20, `r_per_share` = 0.1, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 29.31, `strategy` = orb_long, `symbol` = 2, `target_px` = 29.61 | pass | the orb_long plan ends expired |

**Why:** The stop-limit entry is not triggered before the plan's expiry (expiry_min = 20); the entry is cancelled and the plan ends expired.

<!-- case:playbook.orb_expired end -->

<!-- case:playbook.orb_invalidated begin -->
### `playbook.orb_invalidated`

**orb_long enters and is closed as invalidated**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_invalidated.toml`

**Setup:** A natural session: seed 32, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 15.

```bash
artha case run playbook.orb_invalidated    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_invalidated --dump plan --symbol 15    # the rows behind them, as JSON lines
artha case run playbook.orb_invalidated --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — abstention `no_setup` of `orb_long` on symbol 15 — failed: day_type.p_trend_up = 0.2982 (>= 0.35: fail); 3 times, the last at day 0 10:15
- day 0 10:20 — plan 2 `orb_long` (real): entry stop_limit 43.48, stop 43.26, target 43.77, R/share 0.17, P(target) 0.314 (uncalibrated), E[R net, lo] -0.7377; final status closed
- day 0 10:20 — sizing of plan 2: qty 230 = the smallest of risk 1165, cash 2062, position cap 230, liquidity 43707, bucket 292 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 4 (entry) buy stop_limit (stop 43.43, limit 43.46) × 230: new → filled
- day 0 10:20 — order 5 (stop_loss) sell stop at 43.26 × 230: held → new → cancelled (exit: Invalidated)
- day 0 10:20 — order 6 (take_profit) sell limit at 43.77 × 230: held → new → cancelled (exit: Invalidated)
- day 0 10:22 — fill of order 4 (entry): buy × 230 at 43.43 (reference 43.48, slippage -11.4995 bp, fees 0)
- day 0 10:22 — ledger `release`: reserved -9995.8; balances after: settled 90035.11, unsettled 0, reserved 0
- day 0 10:22 — ledger `buy`: settled -9988.9; balances after: settled 80046.21, unsettled 0, reserved 0
- day 0 11:41 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 0 11:41 — order 7 (exit) sell market × 230: new → filled
- day 0 11:42 — fill of order 7 (exit): sell × 230 at 43.3 (reference 43.3, slippage 0 bp, fees 0.315)
- day 0 11:42 — ledger `sell`: unsettled 9958.685, settles on 2025-01-03; balances after: settled 80046.21, unsettled 19896.2942, reserved 0
- day 0 11:42 — trade closed by invalidated: 230 shares, entry 43.43, exit 43.3, net -30.215, R -0.7728

**Every check of risk decision 2** (approved, day 0 10:20, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0002 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 43.43 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 230 | 0 | pass |
| 14 | `invalid_stop` | 17 | 3 | pass |
| 15 | `insufficient_cash` | 10038.8445 | 90035.11 | pass |
| 16 | `bucket_envelope` | 20003.7345 | 22727.2727 | pass |
| 17 | `position_cap` | 9988.9 | 10000 | pass |
| 18 | `symbol_concentration` | 9988.9 | 10001.971 | pass |
| 19 | `sector_cap` | 9988.9 | 30005.913 | pass |
| 20 | `gross_exposure` | 19973.5 | 70013.797 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 69.8582 | 2000.3942 | pass |
| 23 | `liquidity_cap` | 230 | 43707 | pass |
| 24 | `spread_wide` | 4.5998 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -310 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 43.46, trigger: 43.43, type: stop_limit}, `id` = 2, `minute` = 50, `r_per_share` = 0.17, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 43.26, `strategy` = orb_long, `symbol` = 15, `target_px` = 43.77 | `day_offset` = 0, `entry` = {limit: 43.46, trigger: 43.43, type: stop_limit}, `id` = 2, `minute` = 50, `r_per_share` = 0.17, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 43.26, `strategy` = orb_long, `symbol` = 15, `target_px` = 43.77 | pass | the orb_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 52, `entry_px` = 43.43, `exit` = invalidated, `exit_px` = 43.3, `minute` = 132, `qty` = 230, `r` = -0.7728, `strategy` = orb_long, `symbol` = 15 | `day_offset` = 0, `entry_minute` = 52, `entry_px` = 43.43, `exit` = invalidated, `exit_px` = 43.3, `minute` = 132, `qty` = 230, `r` = -0.7728, `strategy` = orb_long, `symbol` = 15 | pass | the trade exits by invalidated |

**Why:** After entry the price closes below the middle of the opening range (close_below_or_mid); the next minute after the scan the position is closed as invalidated.

<!-- case:playbook.orb_invalidated end -->

<!-- case:playbook.orb_stop begin -->
### `playbook.orb_stop`

**orb_long enters and stops out**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_stop.toml`

**Setup:** A natural session: seed 21, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 11.

```bash
artha case run playbook.orb_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_stop --dump plan --symbol 11    # the rows behind them, as JSON lines
artha case run playbook.orb_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — plan 1 `orb_long` (real): entry stop_limit 390.48, stop 389.49, target 391.53, R/share 0.68, P(target) 0.366 (uncalibrated), E[R net, lo] -0.9172; final status closed
- day 0 09:50 — sizing of plan 1: qty 25 = the smallest of risk 274, cash 230, position cap 25, liquidity 69111, bucket 33 (Kelly scale 1); binding bound position_cap
- day 0 09:50 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 09:50 — order 4 (entry) buy stop_limit (stop 390.17, limit 390.23) × 25: new → filled
- day 0 09:50 — order 5 (stop_loss) sell stop at 389.49 × 25: held → new → filled
- day 0 09:50 — order 6 (take_profit) sell limit at 391.53 × 25: held → new → cancelled (oco: stop triggered)
- day 0 09:54 — fill of order 4 (entry): buy × 25 at 390.23 (reference 390.48, slippage -6.4024 bp, fees 0)
- day 0 09:54 — ledger `release`: reserved -9755.75; balances after: settled 100000, unsettled 0, reserved 9674.42
- day 0 09:54 — ledger `buy`: settled -9755.75; balances after: settled 90244.25, unsettled 0, reserved 9674.42
- day 0 11:27 — fill of order 5 (stop_loss): sell × 25 at 389.31 (reference 389.49, slippage 4.6214 bp, fees 0.2747)
- day 0 11:27 — ledger `sell`: unsettled 9732.4753, settles on 2025-01-03; balances after: settled 90244.25, unsettled 9732.4753, reserved 0
- day 0 11:27 — trade closed by stop: 25 shares, entry 390.23, exit 389.31, net -23.2747, R -1.3691

**Every check of risk decision 2** (approved, day 0 09:50, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 390.17 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 25 | 0 | pass |
| 14 | `invalid_stop` | 68 | 3 | pass |
| 15 | `insufficient_cash` | 9803.0212 | 90325.58 | pass |
| 16 | `bucket_envelope` | 19477.4412 | 22727.2727 | pass |
| 17 | `position_cap` | 9754.25 | 10000 | pass |
| 18 | `symbol_concentration` | 9754.25 | 10000 | pass |
| 19 | `sector_cap` | 19428.67 | 30000 | pass |
| 20 | `gross_exposure` | 19428.67 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 45.0761 | 2000 | pass |
| 23 | `liquidity_cap` | 25 | 69111 | pass |
| 24 | `spread_wide` | 2.0488 | 25 | pass |
| 25 | `order_rate` | 1 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 390.23, trigger: 390.17, type: stop_limit}, `id` = 1, `minute` = 20, `r_per_share` = 0.68, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 389.49, `strategy` = orb_long, `symbol` = 11, `target_px` = 391.53 | `day_offset` = 0, `entry` = {limit: 390.23, trigger: 390.17, type: stop_limit}, `id` = 1, `minute` = 20, `r_per_share` = 0.68, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 389.49, `strategy` = orb_long, `symbol` = 11, `target_px` = 391.53 | pass | the orb_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 24, `entry_px` = 390.23, `exit` = stop, `exit_px` = 389.31, `minute` = 117, `qty` = 25, `r` = -1.3691, `strategy` = orb_long, `symbol` = 11 | `day_offset` = 0, `entry_minute` = 24, `entry_px` = 390.23, `exit` = stop, `exit_px` = 389.31, `minute` = 117, `qty` = 25, `r` = -1.3691, `strategy` = orb_long, `symbol` = 11 | pass | the trade exits by stop |

**Why:** The breakout fails: after the entry fills the price falls back through the plan's stop.

<!-- case:playbook.orb_stop end -->

<!-- case:playbook.orb_target begin -->
### `playbook.orb_target`

**orb_long forms, enters and reaches its target**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_target.toml`

**Setup:** A natural session: seed 12, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 4.

```bash
artha case run playbook.orb_target    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_target --dump plan --symbol 4    # the rows behind them, as JSON lines
artha case run playbook.orb_target --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — plan 1 `orb_long` (real): entry stop_limit 110.26, stop 110.06, target 110.84, R/share 0.26, P(target) 0.3438 (uncalibrated), E[R net, lo] -0.8881; final status closed
- day 0 09:50 — sizing of plan 1: qty 90 = the smallest of risk 738, cash 901, position cap 90, liquidity 88398, bucket 204 (Kelly scale 1); binding bound position_cap
- day 0 09:50 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:50 — order 1 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → filled
- day 0 09:50 — order 2 (stop_loss) sell stop at 110.06 × 0: held → new → cancelled (oco)
- day 0 09:50 — order 3 (take_profit) sell limit at 110.84 × 90: held → new → filled
- day 0 09:50 — ledger `reserve`: reserved 9931.5; balances after: settled 100000, unsettled 0, reserved 9931.5
- day 0 09:51 — fill of order 1 (entry): buy × 90 at 110.34 (reference 110.265, slippage 6.8018 bp, fees 0)
- day 0 09:51 — ledger `release`: reserved -9931.5; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:51 — ledger `buy`: settled -9930.6; balances after: settled 90069.4, unsettled 0, reserved 0
- day 0 09:59 — fill of order 3 (take_profit): sell × 90 at 110.84 (reference 110.84, slippage 0 bp, fees 0.2923)
- day 0 09:59 — ledger `sell`: unsettled 9975.3077, settles on 2025-01-03; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 09:59 — trade closed by target: 90 shares, entry 110.34, exit 110.84, net 44.7077, R 1.9106
- day 0 10:00 — plan 2 `orb_long` (real): entry stop_limit 110.88, stop 110.06, target 110.84, R/share 0.26, P(target) 0.4243 (uncalibrated), E[R net, lo] -0.6252; final status expired
- day 0 10:00 — sizing of plan 2: qty 90 = the smallest of risk 740, cash 812, position cap 90, liquidity 88398, bucket 115 (Kelly scale 1); binding bound position_cap
- day 0 10:00 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:00 — order 4 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → expired (plan expiry)
- day 0 10:00 — order 5 (stop_loss) sell stop at 110.06 × 90: held → cancelled (parent expired)
- day 0 10:00 — order 6 (take_profit) sell limit at 110.84 × 90: held → cancelled (parent expired)
- day 0 10:00 — ledger `reserve`: reserved 9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 9931.5
- day 0 10:20 — plan 3 `orb_long` (real): entry stop_limit 111.22, stop 110.06, target 110.84, R/share 0.26, P(target) 0.405 (uncalibrated), E[R net, lo] -0.6784; final status expired
- day 0 10:20 — sizing of plan 3: qty 90 = the smallest of risk 741, cash 812, position cap 90, liquidity 88398, bucket 115 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 3 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 7 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → expired (plan expiry)
- day 0 10:20 — order 8 (stop_loss) sell stop at 110.06 × 90: held → cancelled (parent expired)
- day 0 10:20 — order 9 (take_profit) sell limit at 110.84 × 90: held → cancelled (parent expired)
- day 0 10:20 — ledger `release`: reserved -9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 10:20 — ledger `reserve`: reserved 9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 9931.5
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6825 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0357 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0001 (> 0: fail); 2 times, the last at day 0 10:40
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.7496 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0286 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:15
- day 0 10:40 — ledger `release`: reserved -9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7619 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.8884 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1761 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 3 times, the last at day 0 11:20
- day 0 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.667 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.1562 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.001 (> 0: fail); 3 times, the last at day 0 11:25
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7298 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.5029 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2324 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:10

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
| 10 | `price_below_min` | 110.32 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 90 | 0 | pass |
| 14 | `invalid_stop` | 26 | 3 | pass |
| 15 | `insufficient_cash` | 9978.444 | 100000 | pass |
| 16 | `bucket_envelope` | 9978.444 | 22727.2727 | pass |
| 17 | `position_cap` | 9928.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9928.8 | 10000 | pass |
| 19 | `sector_cap` | 9928.8 | 30000 | pass |
| 20 | `gross_exposure` | 9928.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 30.4543 | 2000 | pass |
| 23 | `liquidity_cap` | 90 | 88398 | pass |
| 24 | `spread_wide` | 2.7207 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 110.35, trigger: 110.32, type: stop_limit}, `id` = 1, `minute` = 20, `r_per_share` = 0.26, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 110.06, `strategy` = orb_long, `symbol` = 4, `target_px` = 110.84 | `day_offset` = 0, `entry` = {limit: 110.35, trigger: 110.32, type: stop_limit}, `id` = 1, `minute` = 20, `r_per_share` = 0.26, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 110.06, `strategy` = orb_long, `symbol` = 4, `target_px` = 110.84 | pass | the orb_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 21, `entry_px` = 110.34, `exit` = target, `exit_px` = 110.84, `minute` = 29, `qty` = 90, `r` = 1.9106, `strategy` = orb_long, `symbol` = 4 | `day_offset` = 0, `entry_minute` = 21, `entry_px` = 110.34, `exit` = target, `exit_px` = 110.84, `minute` = 29, `qty` = 90, `r` = 1.9106, `strategy` = orb_long, `symbol` = 4 | pass | the trade exits by target |

**Why:** The opening range breaks upward on rising relative volume; the stop-limit entry fills and the price reaches the 2R target.

<!-- case:playbook.orb_target end -->

<!-- case:playbook.orb_time_stop begin -->
### `playbook.orb_time_stop`

**orb_long enters and is closed by its time stop**

**Shows:** [docs/08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open](../08-strategies-and-plans.md#41-orb_long--opening-range-breakout-open) · **Level:** run · **Case file:** `cases/playbook/orb_time_stop.toml`

**Setup:** A natural session: seed 36, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 1.

```bash
artha case run playbook.orb_time_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.orb_time_stop --dump plan --symbol 1    # the rows behind them, as JSON lines
artha case run playbook.orb_time_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — plan 1 `orb_long` (real): entry stop_limit 124.62, stop 124.03, target 126.07, R/share 0.68, P(target) 0.4236 (uncalibrated), E[R net, lo] -0.3987; final status closed
- day 0 09:45 — sizing of plan 1: qty 80 = the smallest of risk 303, cash 797, position cap 80, liquidity 12815, bucket 181 (Kelly scale 1); binding bound position_cap
- day 0 09:45 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:45 — order 1 (entry) buy stop_limit (stop 124.71, limit 124.78) × 80: new → filled
- day 0 09:45 — order 2 (stop_loss) sell stop at 124.03 × 80: held → new → cancelled (exit: TimeStop)
- day 0 09:45 — order 3 (take_profit) sell limit at 126.07 × 80: held → new → cancelled (exit: TimeStop)
- day 0 09:46 — fill of order 1 (entry): buy × 80 at 124.76 (reference 124.62, slippage 11.2342 bp, fees 0)
- day 0 09:46 — ledger `release`: reserved -9982.4; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:46 — ledger `buy`: settled -9980.8; balances after: settled 90019.2, unsettled 0, reserved 0
- day 0 11:45 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 11:45 — order 4 (exit) sell market × 80: new → filled
- day 0 11:46 — fill of order 4 (exit): sell × 80 at 125.11 (reference 125.115, slippage 0.3996 bp, fees 0.2915)
- day 0 11:46 — ledger `sell`: unsettled 10008.5085, settles on 2025-01-03; balances after: settled 90019.2, unsettled 10008.5085, reserved 0
- day 0 11:46 — trade closed by time_stop: 80 shares, entry 124.76, exit 125.11, net 27.7085, R 0.5093
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.0041 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.6085 (>= -0.3: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.7346 (>= 0.8: fail); intraday.vwap_dist_atr = 2.6023 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2226 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0023 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.6233 (>= 0.8: fail); intraday.vwap_dist_atr = 1.7065 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0026 (> 0: fail)
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.6675 (>= 0.8: fail); intraday.vwap_dist_atr = 1.9909 (in [-0.3, 0.8]: fail)
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.7754 (>= 0.8: fail); intraday.vwap_dist_atr = 2.7763 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1825 (in [0.25, 0.6]: fail)
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.4996 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0722 (in [0.25, 0.6]: fail); 4 times, the last at day 0 14:45
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.633 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0966 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.last_vs_high_30m_atr = -1.2106 (>= -0.3: fail); 2 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.9249 (>= 1: fail); intraday.efficiency_30m = 0.0118 (>= 0.4: fail); day_type.p_trend_up = 0.4796 (>= 0.5: fail); 3 times, the last at day 0 15:10

**Every check of risk decision 1** (approved, day 0 09:45, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 124.71 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 80 | 0 | pass |
| 14 | `invalid_stop` | 68 | 3 | pass |
| 15 | `insufficient_cash` | 10026.684 | 100000 | pass |
| 16 | `bucket_envelope` | 10026.684 | 22727.2727 | pass |
| 17 | `position_cap` | 9976.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9976.8 | 10000 | pass |
| 19 | `sector_cap` | 9976.8 | 30000 | pass |
| 20 | `gross_exposure` | 9976.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 65.9958 | 2000 | pass |
| 23 | `liquidity_cap` | 80 | 12815 | pass |
| 24 | `spread_wide` | 4.8146 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -345 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 124.78, trigger: 124.71, type: stop_limit}, `id` = 1, `minute` = 15, `r_per_share` = 0.68, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 124.03, `strategy` = orb_long, `symbol` = 1, `target_px` = 126.07 | `day_offset` = 0, `entry` = {limit: 124.78, trigger: 124.71, type: stop_limit}, `id` = 1, `minute` = 15, `r_per_share` = 0.68, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 124.03, `strategy` = orb_long, `symbol` = 1, `target_px` = 126.07 | pass | the orb_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 16, `entry_px` = 124.76, `exit` = time_stop, `exit_px` = 125.11, `minute` = 136, `qty` = 80, `r` = 0.5093, `strategy` = orb_long, `symbol` = 1 | `day_offset` = 0, `entry_minute` = 16, `entry_px` = 124.76, `exit` = time_stop, `exit_px` = 125.11, `minute` = 136, `qty` = 80, `r` = 0.5093, `strategy` = orb_long, `symbol` = 1 | pass | the trade exits by time_stop |

**Why:** The entry fills but neither the stop nor the target is reached within time_stop_min = 120 minutes, so the time stop closes it.

<!-- case:playbook.orb_time_stop end -->

<!-- case:playbook.plan_cancelled begin -->
### `playbook.plan_cancelled`

**A working plan whose entry is cancelled by command is cancelled**

**Shows:** [docs/08-strategies-and-plans.md#1-contract](../08-strategies-and-plans.md#1-contract) · **Level:** run · **Case file:** `cases/playbook/plan_cancelled.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.46 (found by a search over dev-seed paths): the path of playbook.range_break_expired. A cancel_order command for order 1 (the plan's entry) is sent at 14:25.

![Scripted path of playbook.plan_cancelled: price against minute of session, fills in red](../assets/cases/playbook.plan_cancelled.svg)

```bash
artha case run playbook.plan_cancelled    # the expectations, pass or fail, and the output hash
artha case run playbook.plan_cancelled --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.plan_cancelled --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.9897 (>= -0.3: fail); 4 times, the last at day 0 14:15
- day 0 14:20 — plan 1 `range_break_long` (real): entry stop_limit 51.22, stop 51.13, target 51.43, R/share 0.1, P(target) 0.4392 (uncalibrated), E[R net, lo] -0.893; final status cancelled
- day 0 14:20 — sizing of plan 1: qty 195 = the smallest of risk 1544, cash 1942, position cap 195, liquidity 10604, bucket 264 (Kelly scale 1); binding bound position_cap
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy stop_limit (stop 51.23, limit 51.24) × 195: new → cancelled (cancelled by command)
- day 0 14:20 — order 2 (stop_loss) sell stop at 51.13 × 195: held → cancelled (parent cancelled)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.43 × 195: held → cancelled (parent cancelled)
- day 0 14:20 — ledger `reserve`: reserved 9991.8; balances after: settled 100000, unsettled 0, reserved 9991.8
- day 0 14:25 — ledger `release`: reserved -9991.8; balances after: settled 100000, unsettled 0, reserved 0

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
| plan | `reason` = cancelled by command, `status` = cancelled, `statuses` = [proposed, sized, approved, working, cancelled], `strategy` = range_break_long, `symbol` = 3 | `reason` = cancelled by command, `status` = cancelled, `statuses` = [proposed, sized, approved, working, cancelled], `strategy` = range_break_long, `symbol` = 3 | pass | the plan goes working -> cancelled when its unfilled entry is cancelled |
| order | `reason` = cancelled by command, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `reason` = cancelled by command, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the entry order is cancelled by the command |

**Why:** A plan whose entry ends unfilled is Expired when the entry expired and Cancelled otherwise.

<!-- case:playbook.plan_cancelled end -->

<!-- case:playbook.plunge_expired begin -->
### `playbook.plunge_expired`

**plunge_reclaim_long proposes a plan that expires unentered**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_expired.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only plunge_reclaim_long enabled. Symbol 3 follows a scripted path through 11 waypoints with noise 0.29 (found by a search over dev-seed paths): a plunge after the open and a recovery that never comes back to the entry.

![Scripted path of playbook.plunge_expired: price against minute of session, fills in red](../assets/cases/playbook.plunge_expired.svg)

```bash
artha case run playbook.plunge_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_expired --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.plunge_expired --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.lod_age_min = 15 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.7278 (in [0, 0.8]: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.5637 (in [0, 0.8]: fail); 7 times, the last at day 0 11:05
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.vwap_dist_atr = -0.1539 (in [0, 0.8]: fail)
- day 0 11:15 — plan 1 `plunge_reclaim_long` (real): entry stop_limit 48.82, stop 48.29, target 49.83, R/share 0.54, P(target) 0.1003 (uncalibrated), E[R net, lo] 0.2264; final status expired
- day 0 11:15 — sizing of plan 1: qty 204 = the smallest of risk 421, cash 2037, position cap 204, liquidity 13757, bucket 277 (Kelly scale 1); binding bound position_cap
- day 0 11:15 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 11:15 — order 1 (entry) buy stop_limit (stop 48.83, limit 48.88) × 204: new → expired (plan expiry)
- day 0 11:15 — order 2 (stop_loss) sell stop at 48.29 × 204: held → cancelled (parent expired)
- day 0 11:15 — order 3 (take_profit) sell limit at 49.83 × 204: held → cancelled (parent expired)
- day 0 11:15 — ledger `reserve`: reserved 9971.52; balances after: settled 100000, unsettled 0, reserved 9971.52
- day 0 11:30 — ledger `release`: reserved -9971.52; balances after: settled 100000, unsettled 0, reserved 0

**Every check of risk decision 1** (approved, day 0 11:15, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 48.83 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 204 | 0 | pass |
| 14 | `invalid_stop` | 54 | 3 | pass |
| 15 | `insufficient_cash` | 10011.1266 | 100000 | pass |
| 16 | `bucket_envelope` | 10011.1266 | 13636.3636 | pass |
| 17 | `position_cap` | 9961.32 | 10000 | pass |
| 18 | `symbol_concentration` | 9961.32 | 10000 | pass |
| 19 | `sector_cap` | 9961.32 | 30000 | pass |
| 20 | `gross_exposure` | 9961.32 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 120.9079 | 2000 | pass |
| 23 | `liquidity_cap` | 204 | 49902 | pass |
| 24 | `spread_wide` | 6.1457 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -260 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 48.88, trigger: 48.83, type: stop_limit}, `id` = 1, `minute` = 105, `r_per_share` = 0.54, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 48.29, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 49.83 | `day_offset` = 0, `entry` = {limit: 48.88, trigger: 48.83, type: stop_limit}, `id` = 1, `minute` = 105, `r_per_share` = 0.54, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 48.29, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 49.83 | pass | the plunge_reclaim_long plan ends expired |

**Why:** The limit entry is not reached within expiry_min = 15 minutes.

<!-- case:playbook.plunge_expired end -->

<!-- case:playbook.plunge_reclaim_cond_higher_lows begin -->
### `playbook.plunge_reclaim_cond_higher_lows`

**plunge_reclaim_long: the setup nearly forms but the count of higher lows fails**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_reclaim_cond_higher_lows.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows plunge_reclaim_long on symbol 16 at 10:35.

```bash
artha case run playbook.plunge_reclaim_cond_higher_lows    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_reclaim_cond_higher_lows --dump abstention --symbol 16    # the rows behind them, as JSON lines
artha case run playbook.plunge_reclaim_cond_higher_lows --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 0.8745 (in [0, 0.8]: fail); 7 times, the last at day 0 11:10
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.vwap_dist_atr = 1.7396 (in [0, 0.8]: fail); 3 times, the last at day 0 11:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.higher_lows.missing` = false, `evidence.intraday.higher_lows.norm` = {absent: true}, `evidence.intraday.higher_lows.note` = >= 1: fail, `evidence.intraday.higher_lows.value` = 0, `evidence.intraday.higher_lows.weight` = 0, `failed` = [intraday.higher_lows], `minute` = 65, `strategy` = plunge_reclaim_long, `symbol` = 16 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.higher_lows.missing` = false, `evidence.intraday.higher_lows.norm` = –, `evidence.intraday.higher_lows.note` = >= 1: fail, `evidence.intraday.higher_lows.value` = 0, `evidence.intraday.higher_lows.weight` = 0, `failed` = [intraday.higher_lows], `minute` = 65, `strategy` = plunge_reclaim_long, `symbol` = 16 | pass | Every other forming and setup condition of plunge_reclaim_long passes; intraday.higher_lows fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of plunge_reclaim_long passes; intraday.higher_lows fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.plunge_reclaim_cond_higher_lows end -->

<!-- case:playbook.plunge_reclaim_cond_vwap_cross_count begin -->
### `playbook.plunge_reclaim_cond_vwap_cross_count`

**plunge_reclaim_long: the setup nearly forms but the count of VWAP crossings fails**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_reclaim_cond_vwap_cross_count.toml`

**Setup:** A natural session: seed 2, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows plunge_reclaim_long on symbol 6 at 11:15.

```bash
artha case run playbook.plunge_reclaim_cond_vwap_cross_count    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_reclaim_cond_vwap_cross_count --dump abstention --symbol 6    # the rows behind them, as JSON lines
artha case run playbook.plunge_reclaim_cond_vwap_cross_count --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.9132 (in [0, 0.8]: fail); 2 times, the last at day 0 10:35
- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_cross_count = 4 (<= 3: fail); 2 times, the last at day 0 11:05
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.0497 (in [0, 0.8]: fail); intraday.vwap_cross_count = 5 (<= 3: fail); 4 times, the last at day 0 11:00
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 6 — failed: intraday.vwap_dist_atr = -0.0142 (in [0, 0.8]: fail); intraday.vwap_cross_count = 9 (<= 3: fail); 2 times, the last at day 0 11:25
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 6 — failed: intraday.vwap_cross_count = 10 (<= 3: fail); 2 times, the last at day 0 11:20

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_cross_count.missing` = false, `evidence.intraday.vwap_cross_count.norm` = {absent: true}, `evidence.intraday.vwap_cross_count.note` = <= 3: fail, `evidence.intraday.vwap_cross_count.value` = 10, `evidence.intraday.vwap_cross_count.weight` = 0, `failed` = [intraday.vwap_cross_count], `minute` = 105, `strategy` = plunge_reclaim_long, `symbol` = 6 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_cross_count.missing` = false, `evidence.intraday.vwap_cross_count.norm` = –, `evidence.intraday.vwap_cross_count.note` = <= 3: fail, `evidence.intraday.vwap_cross_count.value` = 10, `evidence.intraday.vwap_cross_count.weight` = 0, `failed` = [intraday.vwap_cross_count], `minute` = 105, `strategy` = plunge_reclaim_long, `symbol` = 6 | pass | Every other forming and setup condition of plunge_reclaim_long passes; intraday.vwap_cross_count fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of plunge_reclaim_long passes; intraday.vwap_cross_count fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.plunge_reclaim_cond_vwap_cross_count end -->

<!-- case:playbook.plunge_reclaim_cond_vwap_dist_atr begin -->
### `playbook.plunge_reclaim_cond_vwap_dist_atr`

**plunge_reclaim_long: the setup nearly forms but the distance from VWAP in ATRs fails**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_reclaim_cond_vwap_dist_atr.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows plunge_reclaim_long on symbol 16 at 11:15.

```bash
artha case run playbook.plunge_reclaim_cond_vwap_dist_atr    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_reclaim_cond_vwap_dist_atr --dump abstention --symbol 16    # the rows behind them, as JSON lines
artha case run playbook.plunge_reclaim_cond_vwap_dist_atr --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = 0.8745 (in [0, 0.8]: fail); 7 times, the last at day 0 11:10
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 11:15 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.vwap_dist_atr = 1.7396 (in [0, 0.8]: fail); 3 times, the last at day 0 11:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_dist_atr.missing` = false, `evidence.intraday.vwap_dist_atr.norm` = {absent: true}, `evidence.intraday.vwap_dist_atr.note` = in [0, 0.8]: fail, `evidence.intraday.vwap_dist_atr.value` = 1.7396, `evidence.intraday.vwap_dist_atr.weight` = 0, `failed` = [intraday.vwap_dist_atr], `minute` = 105, `strategy` = plunge_reclaim_long, `symbol` = 16 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_dist_atr.missing` = false, `evidence.intraday.vwap_dist_atr.norm` = –, `evidence.intraday.vwap_dist_atr.note` = in [0, 0.8]: fail, `evidence.intraday.vwap_dist_atr.value` = 1.7396, `evidence.intraday.vwap_dist_atr.weight` = 0, `failed` = [intraday.vwap_dist_atr], `minute` = 105, `strategy` = plunge_reclaim_long, `symbol` = 16 | pass | Every other forming and setup condition of plunge_reclaim_long passes; intraday.vwap_dist_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of plunge_reclaim_long passes; intraday.vwap_dist_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.plunge_reclaim_cond_vwap_dist_atr end -->

<!-- case:playbook.plunge_stop begin -->
### `playbook.plunge_stop`

**plunge_reclaim_long enters and stops out at a new low**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_stop.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only plunge_reclaim_long enabled. Symbol 3 follows a scripted path through 9 waypoints with noise 0.21 (found by a search over dev-seed paths): a plunge after the open, a partial recovery, then a new low.

![Scripted path of playbook.plunge_stop: price against minute of session, fills in red](../assets/cases/playbook.plunge_stop.svg)

```bash
artha case run playbook.plunge_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_stop --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.plunge_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.0075 (in [0, 0.8]: fail)
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 10:45 — plan 1 `plunge_reclaim_long` (real): entry stop_limit 49.17, stop 48.66, target 50.22, R/share 0.52, P(target) 0.1621 (uncalibrated), E[R net, lo] 0.1076; final status closed
- day 0 10:45 — sizing of plan 1: qty 203 = the smallest of risk 436, cash 2023, position cap 203, liquidity 15414, bucket 275 (Kelly scale 1); binding bound position_cap
- day 0 10:45 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:45 — order 1 (entry) buy stop_limit (stop 49.18, limit 49.25) × 203: new → filled
- day 0 10:45 — order 2 (stop_loss) sell stop at 48.66 × 203: held → new → filled
- day 0 10:45 — order 3 (take_profit) sell limit at 50.22 × 203: held → new → cancelled (oco: stop triggered)
- day 0 10:45 — ledger `reserve`: reserved 9997.75; balances after: settled 100000, unsettled 0, reserved 9997.75
- day 0 10:47 — fill of order 1 (entry): buy × 203 at 49.22 (reference 49.175, slippage 9.151 bp, fees 0); its bar 10:46–10:47: open 49.2, high 49.22, low 49.2, close 49.22, volume 40767
- day 0 10:47 — ledger `release`: reserved -9997.75; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:47 — ledger `buy`: settled -9991.66; balances after: settled 90008.34, unsettled 0, reserved 0
- day 0 11:33 — fill of order 2 (stop_loss): sell × 203 at 48.64 (reference 48.66, slippage 4.1102 bp, fees 0.3082); its bar 11:32–11:33: open 48.67, high 48.67, low 48.64, close 48.64, volume 14986
- day 0 11:33 — ledger `sell`: unsettled 9873.6118, settles on 2025-01-03; balances after: settled 90008.34, unsettled 9873.6118, reserved 0
- day 0 11:33 — trade closed by stop: 203 shares, entry 49.22, exit 48.64, net -118.0482, R -1.1183

**Every check of risk decision 1** (approved, day 0 10:45, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.18 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 203 | 0 | pass |
| 14 | `invalid_stop` | 52 | 3 | pass |
| 15 | `insufficient_cash` | 10033.4577 | 100000 | pass |
| 16 | `bucket_envelope` | 10033.4577 | 13636.3636 | pass |
| 17 | `position_cap` | 9983.54 | 10000 | pass |
| 18 | `symbol_concentration` | 9983.54 | 10000 | pass |
| 19 | `sector_cap` | 9983.54 | 30000 | pass |
| 20 | `gross_exposure` | 9983.54 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 116.2175 | 2000 | pass |
| 23 | `liquidity_cap` | 203 | 49902 | pass |
| 24 | `spread_wide` | 6.1007 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -290 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 49.25, trigger: 49.18, type: stop_limit}, `id` = 1, `minute` = 75, `r_per_share` = 0.52, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 48.66, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 50.22 | `day_offset` = 0, `entry` = {limit: 49.25, trigger: 49.18, type: stop_limit}, `id` = 1, `minute` = 75, `r_per_share` = 0.52, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 48.66, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 50.22 | pass | the plunge_reclaim_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 77, `entry_px` = 49.22, `exit` = stop, `exit_px` = 48.64, `minute` = 123, `qty` = 203, `r` = -1.1183, `strategy` = plunge_reclaim_long, `symbol` = 3 | `day_offset` = 0, `entry_minute` = 77, `entry_px` = 49.22, `exit` = stop, `exit_px` = 48.64, `minute` = 123, `qty` = 203, `r` = -1.1183, `strategy` = plunge_reclaim_long, `symbol` = 3 | pass | the trade exits by stop |

**Why:** After the entry the price makes a new low through the 0.2 ATR stop below the low of the day.

<!-- case:playbook.plunge_stop end -->

<!-- case:playbook.plunge_target begin -->
### `playbook.plunge_target`

**plunge_reclaim_long reclaims VWAP after a plunge and reaches its target**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_target.toml`

**Setup:** A natural session: seed 11, a 20-symbol universe, 4 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 12 on the fourth session.

```bash
artha case run playbook.plunge_target    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_target --dump plan --symbol 12    # the rows behind them, as JSON lines
artha case run playbook.plunge_target --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 11:00 — abstention `no_setup` of `plunge_reclaim_long` on symbol 12 — failed: day_type.p_plunge_recover = 0.1643 (>= 0.4: fail); intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.4394 (in [0, 0.8]: fail); 2 times, the last at day 0 11:20
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 12 — failed: day_type.p_plunge_recover = 0.2056 (>= 0.4: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.8894 (in [0, 0.8]: fail)
- day 1 09:45 — abstention `no_setup` of `orb_long` on symbol 12 — failed: day_type.p_trend_up = 0 (>= 0.35: fail); day_type.p_spike_fade = 1 (<= 0.35: fail)
- day 1 09:50 — abstention `no_setup` of `orb_long` on symbol 12 — failed: intraday.rvol_tod = 1.364 (>= 1.5: fail); day_type.p_trend_up = 0 (>= 0.35: fail); day_type.p_spike_fade = 1 (<= 0.35: fail); 4 times, the last at day 1 10:05
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 4.9384 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1821 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 2 times, the last at day 1 10:35
- day 1 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 4.004 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0018 (> 0: fail); 11 times, the last at day 3 14:20
- day 1 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 2.2103 (in [-0.3, 0.8]: fail); 3 times, the last at day 3 14:15
- day 2 11:05 — abstention `no_setup` of `plunge_reclaim_long` on symbol 12 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.7257 (in [0, 0.8]: fail); 2 times, the last at day 2 11:25
- day 3 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.8062 (in [0, 0.8]: fail); 2 times, the last at day 3 10:35
- day 3 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 12 — failed: intraday.vwap_dist_atr = -1.6908 (in [0, 0.8]: fail); 3 times, the last at day 3 10:50
- day 3 10:55 — plan 7 `plunge_reclaim_long` (real): entry stop_limit 63.51, stop 62.64, target 64.67, R/share 0.9, P(target) 0.2295 (uncalibrated), E[R net, lo] 0.0026; final status closed
- day 3 10:55 — sizing of plan 7: qty 157 = the smallest of risk 258, cash 1568, position cap 157, liquidity 33845, bucket 213 (Kelly scale 1); binding bound position_cap
- day 3 10:55 — risk decision 6 on a plan subject: approved, all 27 checks passed
- day 3 10:55 — order 14 (entry) buy stop_limit (stop 63.54, limit 63.58) × 157: new → filled
- day 3 10:55 — order 15 (stop_loss) sell stop at 62.64 × 0: held → new → cancelled (oco)
- day 3 10:55 — order 16 (take_profit) sell limit at 64.67 × 157: held → new → filled
- day 3 10:56 — fill of order 14 (entry): buy × 157 at 63.57 (reference 63.505, slippage 10.2354 bp, fees 0)
- day 3 10:56 — ledger `release`: reserved -9982.06; balances after: settled 100135.4805, unsettled 0, reserved 0
- day 3 10:56 — ledger `buy`: settled -9980.49; balances after: settled 90154.9905, unsettled 0, reserved 0
- day 3 12:05 — fill of order 16 (take_profit): sell × 157 at 64.67 (reference 64.67, slippage 0 bp, fees 0.3083)
- day 3 12:05 — ledger `sell`: unsettled 10152.8817, settles on 2025-01-08; balances after: settled 90154.9905, unsettled 10152.8817, reserved 0
- day 3 12:05 — trade closed by target: 157 shares, entry 63.57, exit 64.67, net 172.3917, R 1.22
- day 3 14:05 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: intraday.range_30m_atr = 2.3805 (<= 2: fail); day_type.p_trend_up = 0 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -2.345 (>= -0.3: fail); 5 times, the last at day 3 14:40
- day 3 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.794 (>= 0.8: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 6.1283 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0021 (> 0: fail); 3 times, the last at day 3 14:55
- day 3 14:20 — abstention `no_setup` of `range_break_long` on symbol 12 — failed: day_type.p_trend_up = 0 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.2249 (>= -0.3: fail); 5 times, the last at day 3 14:55
- day 3 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 6.6838 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0011 (> 0: fail)
- day 3 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6795 (>= 0.8: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 5.3162 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0045 (> 0: fail); 2 times, the last at day 3 14:40
- day 3 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 6.1244 (in [-0.3, 0.8]: fail)
- day 3 14:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.7074 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 5.2792 (in [-0.3, 0.8]: fail)
- day 3 15:05 — abstention `no_setup` of `power_hour_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.9272 (>= 1: fail); intraday.efficiency_30m = 0.1004 (>= 0.4: fail); day_type.p_trend_up = 0 (>= 0.5: fail)

**Every check of risk decision 6** (approved, day 3 10:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 63.54 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 157 | 0 | pass |
| 14 | `invalid_stop` | 90 | 3 | pass |
| 15 | `insufficient_cash` | 10025.6589 | 100135.4805 | pass |
| 16 | `bucket_envelope` | 10025.6589 | 13654.8383 | pass |
| 17 | `position_cap` | 9975.78 | 10013.5481 | pass |
| 18 | `symbol_concentration` | 9975.78 | 10013.5481 | pass |
| 19 | `sector_cap` | 9975.78 | 30040.6442 | pass |
| 20 | `gross_exposure` | 9975.78 | 70094.8364 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 151.7581 | 2002.7096 | pass |
| 23 | `liquidity_cap` | 157 | 40204 | pass |
| 24 | `spread_wide` | 4.724 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -280 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 3, `entry` = {limit: 63.58, trigger: 63.54, type: stop_limit}, `id` = 7, `minute` = 85, `r_per_share` = 0.9, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 62.64, `strategy` = plunge_reclaim_long, `symbol` = 12, `target_px` = 64.67 | `day_offset` = 3, `entry` = {limit: 63.58, trigger: 63.54, type: stop_limit}, `id` = 7, `minute` = 85, `r_per_share` = 0.9, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 62.64, `strategy` = plunge_reclaim_long, `symbol` = 12, `target_px` = 64.67 | pass | the plunge_reclaim_long plan is entered and closed |
| trade | `day_offset` = 3, `entry_minute` = 86, `entry_px` = 63.57, `exit` = target, `exit_px` = 64.67, `minute` = 155, `qty` = 157, `r` = 1.22, `strategy` = plunge_reclaim_long, `symbol` = 12 | `day_offset` = 3, `entry_minute` = 86, `entry_px` = 63.57, `exit` = target, `exit_px` = 64.67, `minute` = 155, `qty` = 157, `r` = 1.22, `strategy` = plunge_reclaim_long, `symbol` = 12 | pass | the trade exits by target |

**Why:** The price plunges after the open, makes higher lows and crosses back above VWAP; the plan enters and the 2R target fills.

<!-- case:playbook.plunge_target end -->

<!-- case:playbook.plunge_time_stop begin -->
### `playbook.plunge_time_stop`

**plunge_reclaim_long enters and is closed by its time stop**

**Shows:** [docs/08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning](../08-strategies-and-plans.md#43-plunge_reclaim_long--reversal-after-a-morning-plunge-latemorning) · **Level:** run · **Case file:** `cases/playbook/plunge_time_stop.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only plunge_reclaim_long enabled. Symbol 3 follows a scripted path through 7 waypoints with noise 0.25 (found by a search over dev-seed paths): a plunge after the open and a slow, flat recovery.

![Scripted path of playbook.plunge_time_stop: price against minute of session, fills in red](../assets/cases/playbook.plunge_time_stop.svg)

```bash
artha case run playbook.plunge_time_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.plunge_time_stop --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.plunge_time_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.1913 (in [0, 0.8]: fail); 3 times, the last at day 0 10:40
- day 0 10:45 — plan 1 `plunge_reclaim_long` (real): entry stop_limit 49.2, stop 48.88, target 49.86, R/share 0.33, P(target) 0.2949 (uncalibrated), E[R net, lo] 0.1005; final status closed
- day 0 10:45 — sizing of plan 1: qty 203 = the smallest of risk 673, cash 2021, position cap 203, liquidity 15414, bucket 275 (Kelly scale 1); binding bound position_cap
- day 0 10:45 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:45 — order 1 (entry) buy stop_limit (stop 49.21, limit 49.28) × 203: new → filled
- day 0 10:45 — order 2 (stop_loss) sell stop at 48.88 × 203: held → new → cancelled (exit: TimeStop)
- day 0 10:45 — order 3 (take_profit) sell limit at 49.86 × 203: held → new → cancelled (exit: TimeStop)
- day 0 10:45 — ledger `reserve`: reserved 10003.84; balances after: settled 100000, unsettled 0, reserved 10003.84
- day 0 10:47 — fill of order 1 (entry): buy × 203 at 49.22 (reference 49.2, slippage 4.065 bp, fees 0); its bar 10:46–10:47: open 49.21, high 49.22, low 49.21, close 49.22, volume 40767
- day 0 10:47 — ledger `release`: reserved -10003.84; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:47 — ledger `buy`: settled -9991.66; balances after: settled 90008.34, unsettled 0, reserved 0
- day 0 12:45 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 12:45 — order 4 (exit) sell market × 203: new → filled
- day 0 12:46 — fill of order 4 (exit): sell × 203 at 49.56 (reference 49.565, slippage 1.0088 bp, fees 0.3134); its bar 12:45–12:46: open 49.56, high 49.57, low 49.56, close 49.57, volume 3413
- day 0 12:46 — ledger `sell`: unsettled 10060.3666, settles on 2025-01-03; balances after: settled 90008.34, unsettled 10060.3666, reserved 0
- day 0 12:46 — trade closed by time_stop: 203 shares, entry 49.22, exit 49.56, net 68.7066, R 1.0256

**Every check of risk decision 1** (approved, day 0 10:45, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.21 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 203 | 0 | pass |
| 14 | `invalid_stop` | 33 | 3 | pass |
| 15 | `insufficient_cash` | 10039.5781 | 100000 | pass |
| 16 | `bucket_envelope` | 10039.5781 | 13636.3636 | pass |
| 17 | `position_cap` | 9989.63 | 10000 | pass |
| 18 | `symbol_concentration` | 9989.63 | 10000 | pass |
| 19 | `sector_cap` | 9989.63 | 30000 | pass |
| 20 | `gross_exposure` | 9989.63 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 75.3621 | 2000 | pass |
| 23 | `liquidity_cap` | 203 | 49902 | pass |
| 24 | `spread_wide` | 4.065 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -290 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 49.28, trigger: 49.21, type: stop_limit}, `id` = 1, `minute` = 75, `r_per_share` = 0.33, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 48.88, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 49.86 | `day_offset` = 0, `entry` = {limit: 49.28, trigger: 49.21, type: stop_limit}, `id` = 1, `minute` = 75, `r_per_share` = 0.33, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 48.88, `strategy` = plunge_reclaim_long, `symbol` = 3, `target_px` = 49.86 | pass | the plunge_reclaim_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 77, `entry_px` = 49.22, `exit` = time_stop, `exit_px` = 49.56, `minute` = 196, `qty` = 203, `r` = 1.0256, `strategy` = plunge_reclaim_long, `symbol` = 3 | `day_offset` = 0, `entry_minute` = 77, `entry_px` = 49.22, `exit` = time_stop, `exit_px` = 49.56, `minute` = 196, `qty` = 203, `r` = 1.0256, `strategy` = plunge_reclaim_long, `symbol` = 3 | pass | the trade exits by time_stop |

**Why:** The entry fills but the price drifts: time_stop_min = 120 minutes closes it.

<!-- case:playbook.plunge_time_stop end -->

<!-- case:playbook.power_hour_cond_efficiency_30m begin -->
### `playbook.power_hour_cond_efficiency_30m`

**power_hour_long: the setup nearly forms but the 30-minute efficiency ratio fails**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_cond_efficiency_30m.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows power_hour_long on symbol 14 at 15:00.

```bash
artha case run playbook.power_hour_cond_efficiency_30m    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_cond_efficiency_30m --dump abstention --symbol 14    # the rows behind them, as JSON lines
artha case run playbook.power_hour_cond_efficiency_30m --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — plan 1 `orb_long` (real): entry stop_limit 49.56, stop 49.28, target 49.67, R/share 0.13, P(target) 0.4604 (uncalibrated), E[R net, lo] -0.6424; final status expired
- day 0 09:55 — sizing of plan 1: qty 202 = the smallest of risk 1304, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 09:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:55 — order 1 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 09:55 — order 2 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 09:55 — order 3 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
- day 0 10:15 — plan 2 `orb_long` (real): entry stop_limit 49.57, stop 49.28, target 49.67, R/share 0.13, P(target) 0.3975 (uncalibrated), E[R net, lo] -0.8379; final status expired
- day 0 10:15 — sizing of plan 2: qty 202 = the smallest of risk 1297, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 4 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 10:15 — order 5 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 10:15 — order 6 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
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

**Every check of risk decision 1** (approved, day 0 09:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.41 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 202 | 0 | pass |
| 14 | `invalid_stop` | 13 | 3 | pass |
| 15 | `insufficient_cash` | 10030.7241 | 100000 | pass |
| 16 | `bucket_envelope` | 10030.7241 | 22727.2727 | pass |
| 17 | `position_cap` | 9980.82 | 10000 | pass |
| 18 | `symbol_concentration` | 9980.82 | 10000 | pass |
| 19 | `sector_cap` | 9980.82 | 30000 | pass |
| 20 | `gross_exposure` | 9980.82 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 38.6973 | 2000 | pass |
| 23 | `liquidity_cap` | 202 | 10954 | pass |
| 24 | `spread_wide` | 4.0355 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -335 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.efficiency_30m.missing` = false, `evidence.intraday.efficiency_30m.norm` = {absent: true}, `evidence.intraday.efficiency_30m.note` = >= 0.4: fail, `evidence.intraday.efficiency_30m.value` = 0.1333, `evidence.intraday.efficiency_30m.weight` = 0, `failed` = [intraday.efficiency_30m], `minute` = 330, `strategy` = power_hour_long, `symbol` = 14 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.efficiency_30m.missing` = false, `evidence.intraday.efficiency_30m.norm` = –, `evidence.intraday.efficiency_30m.note` = >= 0.4: fail, `evidence.intraday.efficiency_30m.value` = 0.1333, `evidence.intraday.efficiency_30m.weight` = 0, `failed` = [intraday.efficiency_30m], `minute` = 330, `strategy` = power_hour_long, `symbol` = 14 | pass | Every other forming and setup condition of power_hour_long passes; intraday.efficiency_30m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of power_hour_long passes; intraday.efficiency_30m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.power_hour_cond_efficiency_30m end -->

<!-- case:playbook.power_hour_cond_p_trend_up begin -->
### `playbook.power_hour_cond_p_trend_up`

**power_hour_long: the setup nearly forms but the trend-up day-type probability fails**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_cond_p_trend_up.toml`

**Setup:** A natural session: seed 2, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows power_hour_long on symbol 7 at 15:25.

```bash
artha case run playbook.power_hour_cond_p_trend_up    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_cond_p_trend_up --dump abstention --symbol 7    # the rows behind them, as JSON lines
artha case run playbook.power_hour_cond_p_trend_up --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 7 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.496 (in [0, 0.8]: fail); intraday.vwap_cross_count = 7 (<= 3: fail); 8 times, the last at day 0 11:05
- day 0 11:10 — abstention `no_setup` of `plunge_reclaim_long` on symbol 7 — failed: intraday.vwap_dist_atr = 2.0205 (in [0, 0.8]: fail); intraday.vwap_cross_count = 8 (<= 3: fail); 4 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: day_type.p_trend_up = 0.001 (>= 0.4: fail); intraday.vwap_dist_atr = 9.5233 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2193 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0024 (> 0: fail); 4 times, the last at day 0 14:20
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: day_type.p_trend_up = 0.0011 (>= 0.4: fail); intraday.vwap_dist_atr = 9.7043 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.176 (in [0.25, 0.6]: fail); 5 times, the last at day 0 14:40
- day 0 14:25 — abstention `no_setup` of `range_break_long` on symbol 7 — failed: intraday.range_30m_atr = 2.2042 (<= 2: fail); day_type.p_trend_up = 0.0008 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.6154 (>= -0.3: fail); 2 times, the last at day 0 14:30
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.001 (>= 0.4: fail); intraday.vwap_dist_atr = 9.4405 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1632 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 2 times, the last at day 0 14:55
- day 0 14:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.001 (>= 0.4: fail); intraday.vwap_dist_atr = 9.4497 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1622 (in [0.25, 0.6]: fail)
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 7 — failed: intraday.efficiency_30m = 0.2089 (>= 0.4: fail); day_type.p_trend_up = 0.0014 (>= 0.5: fail); 6 times, the last at day 0 15:35
- day 0 15:25 — abstention `no_setup` of `power_hour_long` on symbol 7 — failed: day_type.p_trend_up = 0.0027 (>= 0.5: fail); 3 times, the last at day 0 15:40

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = {absent: true}, `evidence.day_type.p_trend_up.note` = >= 0.5: fail, `evidence.day_type.p_trend_up.value` = 0.0027, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 355, `strategy` = power_hour_long, `symbol` = 7 | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = –, `evidence.day_type.p_trend_up.note` = >= 0.5: fail, `evidence.day_type.p_trend_up.value` = 0.0027, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 355, `strategy` = power_hour_long, `symbol` = 7 | pass | Every other forming and setup condition of power_hour_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of power_hour_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.power_hour_cond_p_trend_up end -->

<!-- case:playbook.power_hour_cond_range_pos begin -->
### `playbook.power_hour_cond_range_pos`

**power_hour_long: the setup nearly forms but the position in the day's range fails**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_cond_range_pos.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows power_hour_long on symbol 14 at 15:15.

```bash
artha case run playbook.power_hour_cond_range_pos    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_cond_range_pos --dump abstention --symbol 14    # the rows behind them, as JSON lines
artha case run playbook.power_hour_cond_range_pos --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — plan 1 `orb_long` (real): entry stop_limit 49.56, stop 49.28, target 49.67, R/share 0.13, P(target) 0.4604 (uncalibrated), E[R net, lo] -0.6424; final status expired
- day 0 09:55 — sizing of plan 1: qty 202 = the smallest of risk 1304, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 09:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:55 — order 1 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 09:55 — order 2 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 09:55 — order 3 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
- day 0 10:15 — plan 2 `orb_long` (real): entry stop_limit 49.57, stop 49.28, target 49.67, R/share 0.13, P(target) 0.3975 (uncalibrated), E[R net, lo] -0.8379; final status expired
- day 0 10:15 — sizing of plan 2: qty 202 = the smallest of risk 1297, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 4 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 10:15 — order 5 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 10:15 — order 6 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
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

**Every check of risk decision 1** (approved, day 0 09:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.41 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 202 | 0 | pass |
| 14 | `invalid_stop` | 13 | 3 | pass |
| 15 | `insufficient_cash` | 10030.7241 | 100000 | pass |
| 16 | `bucket_envelope` | 10030.7241 | 22727.2727 | pass |
| 17 | `position_cap` | 9980.82 | 10000 | pass |
| 18 | `symbol_concentration` | 9980.82 | 10000 | pass |
| 19 | `sector_cap` | 9980.82 | 30000 | pass |
| 20 | `gross_exposure` | 9980.82 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 38.6973 | 2000 | pass |
| 23 | `liquidity_cap` | 202 | 10954 | pass |
| 24 | `spread_wide` | 4.0355 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -335 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.range_pos.missing` = false, `evidence.intraday.range_pos.norm` = {absent: true}, `evidence.intraday.range_pos.note` = >= 0.75: fail, `evidence.intraday.range_pos.value` = 0.7067, `evidence.intraday.range_pos.weight` = 0, `failed` = [intraday.range_pos], `minute` = 345, `strategy` = power_hour_long, `symbol` = 14 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.range_pos.missing` = false, `evidence.intraday.range_pos.norm` = –, `evidence.intraday.range_pos.note` = >= 0.75: fail, `evidence.intraday.range_pos.value` = 0.7067, `evidence.intraday.range_pos.weight` = 0, `failed` = [intraday.range_pos], `minute` = 345, `strategy` = power_hour_long, `symbol` = 14 | pass | Every other forming and setup condition of power_hour_long passes; intraday.range_pos fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of power_hour_long passes; intraday.range_pos fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.power_hour_cond_range_pos end -->

<!-- case:playbook.power_hour_cond_ret_open_sigma begin -->
### `playbook.power_hour_cond_ret_open_sigma`

**power_hour_long: the setup nearly forms but the return since the open in sigmas fails**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_cond_ret_open_sigma.toml`

**Setup:** A natural session: seed 24, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows power_hour_long on symbol 5 at 15:00.

```bash
artha case run playbook.power_hour_cond_ret_open_sigma    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_cond_ret_open_sigma --dump abstention --symbol 5    # the rows behind them, as JSON lines
artha case run playbook.power_hour_cond_ret_open_sigma --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.214 (>= 1.5: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.ret_open_sigma = 0.6375 (>= 0.8: fail); intraday.vwap_dist_atr = 3.4353 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail)
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.0468 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0794 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:40
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.297 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0955 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.ret_open_sigma = 0.9272 (>= 1: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0.3051 (>= 0.4: fail); 6 times, the last at day 0 15:40
- day 0 15:20 — plan 4 `power_hour_long` (real): entry limit 110.77, stop 110.43, target 111.3, R/share 0.35, P(target) 0.3762 (uncalibrated), E[R net, lo] -0.6691; final status rejected
- day 0 15:20 — sizing of plan 4: qty 0 = the smallest of risk 540, cash 694, position cap 90, liquidity 31475, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:20 — risk decision 4 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 5 `power_hour_long` (real): entry limit 110.83, stop 110.5, target 111.35, R/share 0.34, P(target) 0.3508 (uncalibrated), E[R net, lo] -0.676; final status rejected
- day 0 15:25 — sizing of plan 5: qty 0 = the smallest of risk 564, cash 694, position cap 90, liquidity 31387, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:25 — risk decision 5 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)

**Every check of risk decision 4** (rejected, day 0 15:20, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0011 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0002 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 110.78 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 35 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 77355.79 | pass |
| 16 | `bucket_envelope` | 9044.64 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10010.8122 | pass |
| 19 | `sector_cap` | 0 | 30032.4366 | pass |
| 20 | `gross_exposure` | 9069.28 | 70075.6853 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 31.68 | 2002.1624 | pass |
| 23 | `liquidity_cap` | 0 | 46584 | pass |
| 24 | `spread_wide` | 4.5137 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -25 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = {absent: true}, `evidence.intraday.ret_open_sigma.note` = >= 1: fail, `evidence.intraday.ret_open_sigma.value` = 0.9272, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 330, `strategy` = power_hour_long, `symbol` = 5 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = –, `evidence.intraday.ret_open_sigma.note` = >= 1: fail, `evidence.intraday.ret_open_sigma.value` = 0.9272, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 330, `strategy` = power_hour_long, `symbol` = 5 | pass | Every other forming and setup condition of power_hour_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of power_hour_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.power_hour_cond_ret_open_sigma end -->

<!-- case:playbook.power_hour_cond_rvol_tod begin -->
### `playbook.power_hour_cond_rvol_tod`

**power_hour_long: the setup nearly forms but relative volume for the time of day fails**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_cond_rvol_tod.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows power_hour_long on symbol 10 at 15:00.

```bash
artha case run playbook.power_hour_cond_rvol_tod    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_cond_rvol_tod --dump abstention --symbol 10    # the rows behind them, as JSON lines
artha case run playbook.power_hour_cond_rvol_tod --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 6.4817 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1667 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail); 2 times, the last at day 0 14:15
- day 0 14:05 — abstention `no_setup` of `range_break_long` on symbol 10 — failed: intraday.range_30m_atr = 2.4229 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.4748 (>= -0.3: fail); 5 times, the last at day 0 14:25
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 1 (>= 2: fail); intraday.vwap_dist_atr = 6.9821 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1373 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:10
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.vwap_dist_atr = 7.0867 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1667 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail); 2 times, the last at day 0 14:25
- day 0 14:30 — plan 3 `range_break_long` (real): entry stop_limit 45.38, stop 45.23, target 45.71, R/share 0.16, P(target) 0.3577 (uncalibrated), E[R net, lo] -0.7365; final status closed
- day 0 14:30 — sizing of plan 3: qty 220 = the smallest of risk 1118, cash 2192, position cap 220, liquidity 8207, bucket 298 (Kelly scale 1); binding bound position_cap
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.vwap_dist_atr = 7.5096 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.098 (in [0.25, 0.6]: fail)
- day 0 14:30 — risk decision 3 on a plan subject: approved, all 27 checks passed
- day 0 14:30 — order 7 (entry) buy stop_limit (stop 45.39, limit 45.4) × 220: new → filled
- day 0 14:30 — order 8 (stop_loss) sell stop at 45.23 × 0: held → new → cancelled (oco)
- day 0 14:30 — order 9 (take_profit) sell limit at 45.71 × 220: held → new → filled
- day 0 14:31 — fill of order 7 (entry): buy × 220 at 45.4 (reference 45.38, slippage 4.4072 bp, fees 0)
- day 0 14:31 — ledger `release`: reserved -9988; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:31 — ledger `buy`: settled -9988; balances after: settled 90012, unsettled 0, reserved 0
- day 0 14:56 — fill of order 9 (take_profit): sell × 220 at 45.71 (reference 45.71, slippage 0 bp, fees 0.3161)
- day 0 14:56 — ledger `sell`: unsettled 10055.8839, settles on 2025-01-03; balances after: settled 86684.7, unsettled 10055.8839, reserved 0
- day 0 14:56 — trade closed by target: 220 shares, entry 45.4, exit 45.71, net 67.8839, R 1.9285
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.rvol_tod = 0.9824 (>= 1: fail); 6 times, the last at day 0 15:25
- day 0 15:30 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.efficiency_30m = 0.3696 (>= 0.4: fail); intraday.rvol_tod = 0.9893 (>= 1: fail); 3 times, the last at day 0 15:40

**Every check of risk decision 3** (approved, day 0 14:30, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 45.39 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 220 | 0 | pass |
| 14 | `invalid_stop` | 16 | 3 | pass |
| 15 | `insufficient_cash` | 10035.729 | 100000 | pass |
| 16 | `bucket_envelope` | 10035.729 | 13636.3636 | pass |
| 17 | `position_cap` | 9985.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9985.8 | 10000 | pass |
| 19 | `sector_cap` | 9985.8 | 30000 | pass |
| 20 | `gross_exposure` | 9985.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 49.1883 | 2000 | pass |
| 23 | `liquidity_cap` | 220 | 19148 | pass |
| 24 | `spread_wide` | 4.4072 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -60 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = {absent: true}, `evidence.intraday.rvol_tod.note` = >= 1: fail, `evidence.intraday.rvol_tod.value` = 0.9824, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 330, `strategy` = power_hour_long, `symbol` = 10 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.rvol_tod.missing` = false, `evidence.intraday.rvol_tod.norm` = –, `evidence.intraday.rvol_tod.note` = >= 1: fail, `evidence.intraday.rvol_tod.value` = 0.9824, `evidence.intraday.rvol_tod.weight` = 0, `failed` = [intraday.rvol_tod], `minute` = 330, `strategy` = power_hour_long, `symbol` = 10 | pass | Every other forming and setup condition of power_hour_long passes; intraday.rvol_tod fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of power_hour_long passes; intraday.rvol_tod fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.power_hour_cond_rvol_tod end -->

<!-- case:playbook.power_hour_expired begin -->
### `playbook.power_hour_expired`

**power_hour_long proposes a plan that expires unentered**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_expired.toml`

**Setup:** A natural session: seed 19, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 3.

```bash
artha case run playbook.power_hour_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_expired --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.power_hour_expired --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — plan 1 `orb_long` (shadow): entry stop_limit 124.13, stop 123.98, target 124.55, R/share 0.19, P(target) 0.3403 (uncalibrated), E[R net, lo] -1.3813; final status shadow
- day 0 09:50 — abstention `costs_exceed_edge` of `orb_long` on symbol 3 — failed: outcome.exp_r_net_lo = -1.3813 (>= -1: fail); 2 times, the last at day 0 09:55
- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 3 — failed: day_type.p_spike_fade = 0.3939 (<= 0.35: fail); 5 times, the last at day 0 10:25
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 3 — failed: day_type.p_trend_up = 0.2896 (>= 0.35: fail); day_type.p_spike_fade = 0.6021 (<= 0.35: fail)
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9122 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0071 (in [0.25, 0.6]: fail); 16 times, the last at day 0 14:55
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.3084 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.14 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 8 times, the last at day 0 14:50
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.4116 (>= -0.3: fail); 2 times, the last at day 0 14:35
- day 0 14:40 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.0835 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.4341 (>= -0.3: fail)
- day 0 15:00 — plan 3 `power_hour_long` (real): entry limit 127.67, stop 127.49, target 127.96, R/share 0.19, P(target) 0.5396 (uncalibrated), E[R net, lo] -0.7813; final status expired
- day 0 15:00 — sizing of plan 3: qty 70 = the smallest of risk 818, cash 701, position cap 78, liquidity 14182, bucket 70 (Kelly scale 1); binding bound bucket
- day 0 15:00 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 15:00 — order 4 (entry) buy limit at 127.68 × 70: new → expired (plan expiry)
- day 0 15:00 — order 5 (stop_loss) sell stop at 127.49 × 70: held → cancelled (parent expired)
- day 0 15:00 — order 6 (take_profit) sell limit at 127.96 × 70: held → cancelled (parent expired)
- day 0 15:05 — plan 4 `power_hour_long` (real): entry limit 127.93, stop 127.73, target 128.25, R/share 0.21, P(target) 0.5164 (uncalibrated), E[R net, lo] -0.7491; final status closed
- day 0 15:05 — sizing of plan 4: qty 70 = the smallest of risk 747, cash 700, position cap 78, liquidity 14182, bucket 70 (Kelly scale 1); binding bound bucket
- day 0 15:05 — risk decision 3 on a plan subject: approved, all 27 checks passed
- day 0 15:05 — order 7 (entry) buy limit at 127.94 × 70: new → filled
- day 0 15:05 — order 8 (stop_loss) sell stop at 127.73 × 0: held → new → cancelled (oco)
- day 0 15:05 — order 9 (take_profit) sell limit at 128.25 × 70: held → new → filled
- day 0 15:06 — fill of order 7 (entry): buy × 70 at 127.94 (reference 127.935, slippage 0.3908 bp, fees 0)
- day 0 15:06 — ledger `release`: reserved -8955.8; balances after: settled 90005.83, unsettled 9950.2372, reserved 0
- day 0 15:06 — ledger `buy`: settled -8955.8; balances after: settled 81050.03, unsettled 9950.2372, reserved 0
- day 0 15:44 — fill of order 9 (take_profit): sell × 70 at 128.25 (reference 128.25, slippage 0 bp, fees 0.2612)
- day 0 15:44 — ledger `sell`: unsettled 8977.2388, settles on 2025-01-03; balances after: settled 81050.03, unsettled 18927.476, reserved 0
- day 0 15:44 — trade closed by target: 70 shares, entry 127.94, exit 128.25, net 21.4388, R 1.4584

**Every check of risk decision 2** (approved, day 0 15:00, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0.0004 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0007 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 127.68 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 70 | 0 | pass |
| 14 | `invalid_stop` | 19 | 3 | pass |
| 15 | `insufficient_cash` | 8982.288 | 90005.83 | pass |
| 16 | `bucket_envelope` | 8982.288 | 9090.9091 | pass |
| 17 | `position_cap` | 8937.6 | 10000 | pass |
| 18 | `symbol_concentration` | 8937.6 | 9995.6067 | pass |
| 19 | `sector_cap` | 8937.6 | 29986.8202 | pass |
| 20 | `gross_exposure` | 8937.6 | 69969.2471 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 21.3936 | 1999.1213 | pass |
| 23 | `liquidity_cap` | 70 | 14182 | pass |
| 24 | `spread_wide` | 3.1331 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -45 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 127.68, type: limit}, `id` = 3, `minute` = 330, `r_per_share` = 0.19, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 127.49, `strategy` = power_hour_long, `symbol` = 3, `target_px` = 127.96 | `day_offset` = 0, `entry` = {px: 127.68, type: limit}, `id` = 3, `minute` = 330, `r_per_share` = 0.19, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 127.49, `strategy` = power_hour_long, `symbol` = 3, `target_px` = 127.96 | pass | the power_hour_long plan ends expired |

**Why:** The limit entry is not reached within expiry_min = 5 minutes.

<!-- case:playbook.power_hour_expired end -->

<!-- case:playbook.power_hour_rejected begin -->
### `playbook.power_hour_rejected`

**A power_hour_long plan rejected by the risk gate**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_rejected.toml`

**Setup:** A natural session: seed 15, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 1.

```bash
artha case run playbook.power_hour_rejected    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_rejected --dump plan --symbol 1    # the rows behind them, as JSON lines
artha case run playbook.power_hour_rejected --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 1 — failed: intraday.rvol_tod = 1.212 (>= 1.5: fail)
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.6566 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.191 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:15
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.8092 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.7834 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9638 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1489 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0022 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.8418 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0016 (> 0: fail); 6 times, the last at day 0 14:30
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.9924 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.4231 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.9334 (>= -0.3: fail); 3 times, the last at day 0 14:40
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.3822 (<= 2: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.4518 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.efficiency_30m = 0.3125 (>= 0.4: fail); 4 times, the last at day 0 15:20
- day 0 15:10 — plan 9 `power_hour_long` (real): entry limit 158.96, stop 158.33, target 159.93, R/share 0.64, P(target) 0.3918 (uncalibrated), E[R net, lo] -0.4217; final status rejected
- day 0 15:10 — sizing of plan 9: qty 0 = the smallest of risk 334, cash 361, position cap 62, liquidity 33287, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:10 — risk decision 8 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 11 `power_hour_long` (real): entry limit 159.81, stop 159.16, target 160.81, R/share 0.66, P(target) 0.2666 (uncalibrated), E[R net, lo] -0.4416; final status rejected
- day 0 15:25 — sizing of plan 11: qty 0 = the smallest of risk 326, cash 359, position cap 62, liquidity 33138, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:25 — risk decision 10 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:30 — plan 12 `power_hour_long` (real): entry limit 160.29, stop 159.64, target 161.29, R/share 0.66, P(target) 0.238 (uncalibrated), E[R net, lo] -0.435; final status rejected
- day 0 15:30 — sizing of plan 12: qty 0 = the smallest of risk 326, cash 358, position cap 62, liquidity 33358, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:30 — risk decision 11 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:35 — plan 14 `power_hour_long` (real): entry limit 160.69, stop 160.04, target 161.69, R/share 0.66, P(target) 0.1731 (uncalibrated), E[R net, lo] -0.4695; final status rejected
- day 0 15:35 — sizing of plan 14: qty 0 = the smallest of risk 321, cash 357, position cap 62, liquidity 33237, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:35 — risk decision 13 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:40 — plan 16 `power_hour_long` (real): entry limit 160.9, stop 160.26, target 161.88, R/share 0.65, P(target) 0.1091 (uncalibrated), E[R net, lo] -0.3687; final status rejected
- day 0 15:40 — sizing of plan 16: qty 0 = the smallest of risk 325, cash 356, position cap 62, liquidity 33523, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:40 — risk decision 16 on a plan subject: rejected by `bucket_closed` (value 1, limit 0), `zero_quantity` (value 0, limit 0)

**Every check of risk decision 8** (rejected, day 0 15:10, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0005 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 158.97 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 64 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 57675.3 | pass |
| 16 | `bucket_envelope` | 9006.9 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000.0325 | pass |
| 19 | `sector_cap` | 3685.08 | 30000.0976 | pass |
| 20 | `gross_exposure` | 12727.68 | 70000.2277 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 74.34 | 2000.0065 | pass |
| 23 | `liquidity_cap` | 0 | 56773 | pass |
| 24 | `spread_wide` | 1.8872 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -35 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 158.97, type: limit}, `id` = 9, `minute` = 340, `r_per_share` = 0.64, `reason` = ZeroQuantity, `status` = rejected, `statuses` = [proposed, rejected], `stop_px` = 158.33, `strategy` = power_hour_long, `symbol` = 1, `target_px` = 159.93 | `day_offset` = 0, `entry` = {px: 158.97, type: limit}, `id` = 9, `minute` = 340, `r_per_share` = 0.64, `reason` = ZeroQuantity, `status` = rejected, `statuses` = [proposed, rejected], `stop_px` = 158.33, `strategy` = power_hour_long, `symbol` = 1, `target_px` = 159.93 | pass | the power_hour_long plan ends rejected |

**Why:** The plan is sized and sent to the gate, which rejects it; the plan ends rejected and no order is created.

<!-- case:playbook.power_hour_rejected end -->

<!-- case:playbook.power_hour_session_end begin -->
### `playbook.power_hour_session_end`

**power_hour_long has no time stop of its own: its position is closed at flat_by (session end)**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_session_end.toml`

**Setup:** A natural session: seed 17, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 5.

```bash
artha case run playbook.power_hour_session_end    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_session_end --dump plan --symbol 5    # the rows behind them, as JSON lines
artha case run playbook.power_hour_session_end --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.2876 (>= 1.5: fail); 2 times, the last at day 0 09:55
- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.3433 (>= 0.35: fail); day_type.p_spike_fade = 0.4888 (<= 0.35: fail)
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.4741 (>= 1.5: fail); day_type.p_trend_up = 0.3346 (>= 0.35: fail); day_type.p_spike_fade = 0.5297 (<= 0.35: fail); 3 times, the last at day 0 10:15
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.4002 (>= 1.5: fail); day_type.p_spike_fade = 0.4709 (<= 0.35: fail); 2 times, the last at day 0 10:25
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.4544 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0882 (in [0.25, 0.6]: fail); 9 times, the last at day 0 14:00
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.955 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1034 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail); 7 times, the last at day 0 14:55
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.9976 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0021 (> 0: fail)
- day 0 14:05 — plan 1 `range_break_long` (real): entry stop_limit 46.91, stop 46.71, target 47.37, R/share 0.22, P(target) 0.3411 (uncalibrated), E[R net, lo] -0.5446; final status closed
- day 0 14:05 — sizing of plan 1: qty 213 = the smallest of risk 873, cash 2120, position cap 213, liquidity 23186, bucket 289 (Kelly scale 1); binding bound position_cap
- day 0 14:05 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:05 — order 1 (entry) buy stop_limit (stop 46.93, limit 46.94) × 213: new → filled
- day 0 14:05 — order 2 (stop_loss) sell stop at 46.71 × 213: held → new → filled
- day 0 14:05 — order 3 (take_profit) sell limit at 47.37 × 213: held → new → cancelled (oco: stop triggered)
- day 0 14:09 — fill of order 1 (entry): buy × 213 at 46.94 (reference 46.915, slippage 5.3288 bp, fees 0)
- day 0 14:09 — ledger `release`: reserved -9998.22; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:09 — ledger `buy`: settled -9998.22; balances after: settled 90001.78, unsettled 0, reserved 0
- day 0 14:15 — fill of order 2 (stop_loss): sell × 213 at 46.71 (reference 46.71, slippage 0 bp, fees 0.3119)
- day 0 14:15 — ledger `sell`: unsettled 9948.9181, settles on 2025-01-03; balances after: settled 86499.49, unsettled 9948.9181, reserved 0
- day 0 14:15 — trade closed by stop: 213 shares, entry 46.94, exit 46.71, net -49.3019, R -1.0521
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0 (>= 0.4: fail); day_type.p_trend_up = 0.495 (>= 0.5: fail); 3 times, the last at day 0 15:10
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0 (>= 0.4: fail); 4 times, the last at day 0 15:30
- day 0 15:35 — plan 4 `power_hour_long` (real): entry limit 47.47, stop 47.31, target 47.73, R/share 0.17, P(target) 0.2415 (uncalibrated), E[R net, lo] -0.6979; final status closed
- day 0 15:35 — sizing of plan 4: qty 190 = the smallest of risk 1099, cash 1812, position cap 210, liquidity 22775, bucket 190 (Kelly scale 1); binding bound bucket
- day 0 15:35 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 15:35 — order 7 (entry) buy limit at 47.48 × 190: new → filled
- day 0 15:35 — order 8 (stop_loss) sell stop at 47.31 × 190: held → new → cancelled (exit: SessionEnd)
- day 0 15:35 — order 9 (take_profit) sell limit at 47.73 × 190: held → new → cancelled (exit: SessionEnd)
- day 0 15:36 — fill of order 7 (entry): buy × 190 at 47.46 (reference 47.47, slippage -2.1066 bp, fees 0)
- day 0 15:36 — ledger `release`: reserved -9021.2; balances after: settled 86499.49, unsettled 13467.1684, reserved 0
- day 0 15:36 — ledger `buy`: settled -9017.4; balances after: settled 77482.09, unsettled 13467.1684, reserved 0
- day 0 15:50 — risk decision 5 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 10 (exit) sell market × 190: new → filled
- day 0 15:51 — fill of order 10 (exit): sell × 190 at 47.61 (reference 47.64, slippage 6.2972 bp, fees 0.283)
- day 0 15:51 — ledger `sell`: unsettled 9045.617, settles on 2025-01-03; balances after: settled 77482.09, unsettled 22512.7854, reserved 0
- day 0 15:51 — trade closed by session_end: 190 shares, entry 47.46, exit 47.61, net 28.217, R 0.8736

**Every check of risk decision 1** (approved, day 0 14:05, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 46.93 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 213 | 0 | pass |
| 14 | `invalid_stop` | 22 | 3 | pass |
| 15 | `insufficient_cash` | 10046.0704 | 100000 | pass |
| 16 | `bucket_envelope` | 10046.0704 | 13636.3636 | pass |
| 17 | `position_cap` | 9996.09 | 10000 | pass |
| 18 | `symbol_concentration` | 9996.09 | 10000 | pass |
| 19 | `sector_cap` | 9996.09 | 30000 | pass |
| 20 | `gross_exposure` | 9996.09 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 60.9491 | 2000 | pass |
| 23 | `liquidity_cap` | 213 | 35243 | pass |
| 24 | `spread_wide` | 6.3945 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -85 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 47.48, type: limit}, `id` = 4, `minute` = 365, `r_per_share` = 0.17, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 47.31, `strategy` = power_hour_long, `symbol` = 5, `target_px` = 47.73 | `day_offset` = 0, `entry` = {px: 47.48, type: limit}, `id` = 4, `minute` = 365, `r_per_share` = 0.17, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 47.31, `strategy` = power_hour_long, `symbol` = 5, `target_px` = 47.73 | pass | the power_hour_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 366, `entry_px` = 47.46, `exit` = session_end, `exit_px` = 47.61, `minute` = 381, `qty` = 190, `r` = 0.8736, `strategy` = power_hour_long, `symbol` = 5 | `day_offset` = 0, `entry_minute` = 366, `entry_px` = 47.46, `exit` = session_end, `exit_px` = 47.61, `minute` = 381, `qty` = 190, `r` = 0.8736, `strategy` = power_hour_long, `symbol` = 5 | pass | the trade exits by session_end |

**Why:** power_hour_long sets no time_stop_min, so its time stop is flat_by (15:50) and the exit reason is session_end: the kernel checks flat_by before the time stop. This case stands for the playbook's time stop (see contract-changes.md).

<!-- case:playbook.power_hour_session_end end -->

<!-- case:playbook.power_hour_stop begin -->
### `playbook.power_hour_stop`

**power_hour_long enters and stops out**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_stop.toml`

**Setup:** A natural session: seed 12, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 4 on the second session.

```bash
artha case run playbook.power_hour_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_stop --dump plan --symbol 4    # the rows behind them, as JSON lines
artha case run playbook.power_hour_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — plan 1 `orb_long` (real): entry stop_limit 110.26, stop 110.06, target 110.84, R/share 0.26, P(target) 0.3438 (uncalibrated), E[R net, lo] -0.8881; final status closed
- day 0 09:50 — sizing of plan 1: qty 90 = the smallest of risk 738, cash 901, position cap 90, liquidity 88398, bucket 204 (Kelly scale 1); binding bound position_cap
- day 0 09:50 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:50 — order 1 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → filled
- day 0 09:50 — order 2 (stop_loss) sell stop at 110.06 × 0: held → new → cancelled (oco)
- day 0 09:50 — order 3 (take_profit) sell limit at 110.84 × 90: held → new → filled
- day 0 09:50 — ledger `reserve`: reserved 9931.5; balances after: settled 100000, unsettled 0, reserved 9931.5
- day 0 09:51 — fill of order 1 (entry): buy × 90 at 110.34 (reference 110.265, slippage 6.8018 bp, fees 0)
- day 0 09:51 — ledger `release`: reserved -9931.5; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:51 — ledger `buy`: settled -9930.6; balances after: settled 90069.4, unsettled 0, reserved 0
- day 0 09:59 — fill of order 3 (take_profit): sell × 90 at 110.84 (reference 110.84, slippage 0 bp, fees 0.2923)
- day 0 09:59 — ledger `sell`: unsettled 9975.3077, settles on 2025-01-03; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 09:59 — trade closed by target: 90 shares, entry 110.34, exit 110.84, net 44.7077, R 1.9106
- day 0 10:00 — plan 2 `orb_long` (real): entry stop_limit 110.88, stop 110.06, target 110.84, R/share 0.26, P(target) 0.4243 (uncalibrated), E[R net, lo] -0.6252; final status expired
- day 0 10:00 — sizing of plan 2: qty 90 = the smallest of risk 740, cash 812, position cap 90, liquidity 88398, bucket 115 (Kelly scale 1); binding bound position_cap
- day 0 10:00 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:00 — order 4 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → expired (plan expiry)
- day 0 10:00 — order 5 (stop_loss) sell stop at 110.06 × 90: held → cancelled (parent expired)
- day 0 10:00 — order 6 (take_profit) sell limit at 110.84 × 90: held → cancelled (parent expired)
- day 0 10:00 — ledger `reserve`: reserved 9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 9931.5
- day 0 10:20 — plan 3 `orb_long` (real): entry stop_limit 111.22, stop 110.06, target 110.84, R/share 0.26, P(target) 0.405 (uncalibrated), E[R net, lo] -0.6784; final status expired
- day 0 10:20 — sizing of plan 3: qty 90 = the smallest of risk 741, cash 812, position cap 90, liquidity 88398, bucket 115 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 3 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 7 (entry) buy stop_limit (stop 110.32, limit 110.35) × 90: new → expired (plan expiry)
- day 0 10:20 — order 8 (stop_loss) sell stop at 110.06 × 90: held → cancelled (parent expired)
- day 0 10:20 — order 9 (take_profit) sell limit at 110.84 × 90: held → cancelled (parent expired)
- day 0 10:20 — ledger `release`: reserved -9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 10:20 — ledger `reserve`: reserved 9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 9931.5
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.6825 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0357 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0001 (> 0: fail); 2 times, the last at day 0 10:40
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.7496 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0286 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:15
- day 0 10:40 — ledger `release`: reserved -9931.5; balances after: settled 90069.4, unsettled 9975.3077, reserved 0
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7619 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.8884 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1761 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 3 times, the last at day 0 11:20
- day 0 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.667 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.1562 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.001 (> 0: fail); 3 times, the last at day 0 11:25
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7298 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.5029 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2324 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:10
- day 1 07:00 — ledger `settle`: settled 9975.3077, unsettled -9975.3077, settles on 2025-01-03; balances after: settled 100044.7077, unsettled 0, reserved 0
- day 1 09:50 — abstention `no_setup` of `orb_long` on symbol 4 — failed: intraday.rvol_tod = 1.3218 (>= 1.5: fail); day_type.p_trend_up = 0.1867 (>= 0.35: fail); 8 times, the last at day 1 10:25
- day 1 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: day_type.p_trend_up = 0.3634 (>= 0.4: fail); intraday.vwap_dist_atr = 8.2508 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0717 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0009 (> 0: fail); 4 times, the last at day 1 14:30
- day 1 14:05 — abstention `no_setup` of `range_break_long` on symbol 4 — failed: intraday.range_30m_atr = 2.2585 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.1598 (>= -0.3: fail); 4 times, the last at day 1 14:30
- day 1 14:10 — abstention `no_setup` of `range_break_long` on symbol 4 — failed: intraday.range_30m_atr = 2.1767 (<= 2: fail); 2 times, the last at day 1 14:15
- day 1 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.vwap_dist_atr = 9.4234 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 5 times, the last at day 1 14:55
- … and 23 more steps of the same kind (`--dump` prints every row).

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
| 10 | `price_below_min` | 110.32 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 90 | 0 | pass |
| 14 | `invalid_stop` | 26 | 3 | pass |
| 15 | `insufficient_cash` | 9978.444 | 100000 | pass |
| 16 | `bucket_envelope` | 9978.444 | 22727.2727 | pass |
| 17 | `position_cap` | 9928.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9928.8 | 10000 | pass |
| 19 | `sector_cap` | 9928.8 | 30000 | pass |
| 20 | `gross_exposure` | 9928.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 30.4543 | 2000 | pass |
| 23 | `liquidity_cap` | 90 | 88398 | pass |
| 24 | `spread_wide` | 2.7207 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 1, `entry` = {px: 113.21, type: limit}, `id` = 5, `minute` = 330, `r_per_share` = 0.27, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 112.94, `strategy` = power_hour_long, `symbol` = 4, `target_px` = 113.61 | `day_offset` = 1, `entry` = {px: 113.21, type: limit}, `id` = 5, `minute` = 330, `r_per_share` = 0.27, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 112.94, `strategy` = power_hour_long, `symbol` = 4, `target_px` = 113.61 | pass | the power_hour_long plan is entered and closed |
| trade | `day_offset` = 1, `entry_minute` = 332, `entry_px` = 113.21, `exit` = stop, `exit_px` = 112.91, `minute` = 354, `qty` = 79, `r` = -1.1234, `strategy` = power_hour_long, `symbol` = 4 | `day_offset` = 1, `entry_minute` = 332, `entry_px` = 113.21, `exit` = stop, `exit_px` = 112.91, `minute` = 354, `qty` = 79, `r` = -1.1234, `strategy` = power_hour_long, `symbol` = 4 | pass | the trade exits by stop |

**Why:** The plan enters at 15:00 and the price falls through the 1.5 ATR stop.

<!-- case:playbook.power_hour_stop end -->

<!-- case:playbook.power_hour_target begin -->
### `playbook.power_hour_target`

**power_hour_long enters in the last hour and reaches its target**

**Shows:** [docs/08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour](../08-strategies-and-plans.md#46-power_hour_long--late-continuation-powerhour) · **Level:** run · **Case file:** `cases/playbook/power_hour_target.toml`

**Setup:** A natural session: seed 22, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 18.

```bash
artha case run playbook.power_hour_target    # the expectations, pass or fail, and the output hash
artha case run playbook.power_hour_target --dump plan --symbol 18    # the rows behind them, as JSON lines
artha case run playbook.power_hour_target --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 18 — failed: day_type.p_trend_up = 0.0312 (>= 0.35: fail); day_type.p_spike_fade = 0.9548 (<= 0.35: fail); 3 times, the last at day 0 09:55
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.ret_open_sigma = 0.6738 (>= 0.8: fail); intraday.above_vwap_frac = 0.6957 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.4636 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1685 (in [0.25, 0.6]: fail)
- day 0 14:00 — plan 1 `range_break_long` (real): entry stop_limit 399.1, stop 397.76, target 401.93, R/share 1.39, P(target) 0.3655 (uncalibrated), E[R net, lo] -0.4801; final status closed
- day 0 14:00 — sizing of plan 1: qty 8 = the smallest of risk 156, cash 224, position cap 25, liquidity 125557, bucket 8 (Kelly scale 1); binding bound bucket
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.vwap_dist_atr = 1.8603 (in [-0.3, 0.8]: fail)
- day 0 14:00 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 14:00 — order 4 (entry) buy stop_limit (stop 399.15, limit 399.24) × 8: new → filled
- day 0 14:00 — order 5 (stop_loss) sell stop at 397.76 × 0: held → new → cancelled (oco)
- day 0 14:00 — order 6 (take_profit) sell limit at 401.93 × 8: held → new → filled
- day 0 14:01 — fill of order 4 (entry): buy × 8 at 399.19 (reference 399.095, slippage 2.3804 bp, fees 0)
- day 0 14:01 — ledger `release`: reserved -3193.92; balances after: settled 100000, unsettled 0, reserved 9986.76
- day 0 14:01 — ledger `buy`: settled -3193.52; balances after: settled 96806.48, unsettled 0, reserved 9986.76
- day 0 14:34 — fill of order 6 (take_profit): sell × 8 at 401.93 (reference 401.93, slippage 0 bp, fees 0.0907)
- day 0 14:34 — ledger `sell`: unsettled 3215.3493, settles on 2025-01-03; balances after: settled 96806.48, unsettled 3215.3493, reserved 0
- day 0 14:34 — trade closed by target: 8 shares, entry 399.19, exit 401.93, net 21.8293, R 1.9631
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.vwap_dist_atr = 4.9181 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0667 (in [0.25, 0.6]: fail); 3 times, the last at day 0 14:55
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.vwap_dist_atr = 5.059 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0667 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 2 times, the last at day 0 14:50
- day 0 15:00 — plan 4 `power_hour_long` (real): entry limit 404.95, stop 403.38, target 407.33, R/share 1.58, P(target) 0.3701 (uncalibrated), E[R net, lo] -0.3456; final status closed
- day 0 15:00 — sizing of plan 4: qty 22 = the smallest of risk 139, cash 237, position cap 24, liquidity 125557, bucket 22 (Kelly scale 1); binding bound bucket
- day 0 15:00 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 15:00 — order 7 (entry) buy limit at 404.96 × 22: new → filled
- day 0 15:00 — order 8 (stop_loss) sell stop at 403.38 × 0: held → new → cancelled (oco)
- day 0 15:00 — order 9 (take_profit) sell limit at 407.33 × 22: held → new → filled
- day 0 15:01 — fill of order 7 (entry): buy × 22 at 404.96 (reference 404.945, slippage 0.3704 bp, fees 0)
- day 0 15:01 — ledger `release`: reserved -8909.12; balances after: settled 96806.48, unsettled 3215.3493, reserved 0
- day 0 15:01 — ledger `buy`: settled -8909.12; balances after: settled 87897.36, unsettled 3215.3493, reserved 0
- day 0 15:13 — fill of order 9 (take_profit): sell × 22 at 407.33 (reference 407.33, slippage 0 bp, fees 0.2528)
- day 0 15:13 — ledger `sell`: unsettled 8961.0072, settles on 2025-01-03; balances after: settled 87897.36, unsettled 12176.3565, reserved 0
- day 0 15:13 — trade closed by target: 22 shares, entry 404.96, exit 407.33, net 51.8872, R 1.4927
- day 0 15:15 — plan 5 `power_hour_long` (real): entry limit 407.24, stop 405.74, target 409.51, R/share 1.51, P(target) 0.3345 (uncalibrated), E[R net, lo] -0.3746; final status rejected
- day 0 15:15 — sizing of plan 5: qty 0 = the smallest of risk 145, cash 214, position cap 24, liquidity 125557, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:15 — risk decision 5 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:20 — plan 7 `power_hour_long` (real): entry limit 407.54, stop 406.09, target 409.74, R/share 1.46, P(target) 0.303 (uncalibrated), E[R net, lo] -0.3998; final status rejected
- day 0 15:20 — sizing of plan 7: qty 0 = the smallest of risk 149, cash 214, position cap 24, liquidity 125557, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:20 — risk decision 7 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 10 `power_hour_long` (real): entry limit 407.77, stop 406.36, target 409.91, R/share 1.42, P(target) 0.2793 (uncalibrated), E[R net, lo] -0.4254; final status rejected
- day 0 15:25 — sizing of plan 10: qty 0 = the smallest of risk 152, cash 214, position cap 24, liquidity 125557, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:25 — risk decision 10 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:30 — abstention `no_setup` of `power_hour_long` on symbol 18 — failed: intraday.efficiency_30m = 0.3938 (>= 0.4: fail); 3 times, the last at day 0 15:40

**Every check of risk decision 5** (rejected, day 0 15:15, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 407.25 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 151 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 87897.36 | pass |
| 16 | `bucket_envelope` | 8909.12 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10007.3716 | pass |
| 19 | `sector_cap` | 0 | 30022.115 | pass |
| 20 | `gross_exposure` | 0 | 70051.6016 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2001.4743 | pass |
| 23 | `liquidity_cap` | 0 | 125557 | pass |
| 24 | `spread_wide` | 1.7189 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -30 | 0 | pass |

**Every check of risk decision 2** (approved, day 0 14:00, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 399.15 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 8 | 0 | pass |
| 14 | `invalid_stop` | 139 | 3 | pass |
| 15 | `insufficient_cash` | 3209.166 | 90013.24 | pass |
| 16 | `bucket_envelope` | 13195.926 | 13636.3636 | pass |
| 17 | `position_cap` | 3193.2 | 10000 | pass |
| 18 | `symbol_concentration` | 3193.2 | 10000 | pass |
| 19 | `sector_cap` | 3193.2 | 30000 | pass |
| 20 | `gross_exposure` | 13179.96 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 134.0439 | 2000 | pass |
| 23 | `liquidity_cap` | 8 | 125557 | pass |
| 24 | `spread_wide` | 1.754 | 25 | pass |
| 25 | `order_rate` | 1 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -90 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 404.96, type: limit}, `id` = 4, `minute` = 330, `r_per_share` = 1.58, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 403.38, `strategy` = power_hour_long, `symbol` = 18, `target_px` = 407.33 | `day_offset` = 0, `entry` = {px: 404.96, type: limit}, `id` = 4, `minute` = 330, `r_per_share` = 1.58, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 403.38, `strategy` = power_hour_long, `symbol` = 18, `target_px` = 407.33 | pass | the power_hour_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 331, `entry_px` = 404.96, `exit` = target, `exit_px` = 407.33, `minute` = 343, `qty` = 22, `r` = 1.4927, `strategy` = power_hour_long, `symbol` = 18 | `day_offset` = 0, `entry_minute` = 331, `entry_px` = 404.96, `exit` = target, `exit_px` = 407.33, `minute` = 343, `qty` = 22, `r` = 1.4927, `strategy` = power_hour_long, `symbol` = 18 | pass | the trade exits by target |

**Why:** A strong trend day: after 15:00 the price holds the top of its range on high relative volume; the plan enters and the 1.5R target fills.

<!-- case:playbook.power_hour_target end -->

<!-- case:playbook.range_break_cond_last_vs_high_30m_atr begin -->
### `playbook.range_break_cond_last_vs_high_30m_atr`

**range_break_long: the setup nearly forms but the distance below the 30-minute high fails**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_cond_last_vs_high_30m_atr.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_break_long on symbol 14 at 14:50.

```bash
artha case run playbook.range_break_cond_last_vs_high_30m_atr    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_cond_last_vs_high_30m_atr --dump abstention --symbol 14    # the rows behind them, as JSON lines
artha case run playbook.range_break_cond_last_vs_high_30m_atr --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — plan 1 `orb_long` (real): entry stop_limit 49.56, stop 49.28, target 49.67, R/share 0.13, P(target) 0.4604 (uncalibrated), E[R net, lo] -0.6424; final status expired
- day 0 09:55 — sizing of plan 1: qty 202 = the smallest of risk 1304, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 09:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:55 — order 1 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 09:55 — order 2 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 09:55 — order 3 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
- day 0 10:15 — plan 2 `orb_long` (real): entry stop_limit 49.57, stop 49.28, target 49.67, R/share 0.13, P(target) 0.3975 (uncalibrated), E[R net, lo] -0.8379; final status expired
- day 0 10:15 — sizing of plan 2: qty 202 = the smallest of risk 1297, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 4 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 10:15 — order 5 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 10:15 — order 6 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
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

**Every check of risk decision 1** (approved, day 0 09:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.41 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 202 | 0 | pass |
| 14 | `invalid_stop` | 13 | 3 | pass |
| 15 | `insufficient_cash` | 10030.7241 | 100000 | pass |
| 16 | `bucket_envelope` | 10030.7241 | 22727.2727 | pass |
| 17 | `position_cap` | 9980.82 | 10000 | pass |
| 18 | `symbol_concentration` | 9980.82 | 10000 | pass |
| 19 | `sector_cap` | 9980.82 | 30000 | pass |
| 20 | `gross_exposure` | 9980.82 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 38.6973 | 2000 | pass |
| 23 | `liquidity_cap` | 202 | 10954 | pass |
| 24 | `spread_wide` | 4.0355 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -335 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.last_vs_high_30m_atr.missing` = false, `evidence.intraday.last_vs_high_30m_atr.norm` = {absent: true}, `evidence.intraday.last_vs_high_30m_atr.note` = >= -0.3: fail, `evidence.intraday.last_vs_high_30m_atr.value` = -0.5543, `evidence.intraday.last_vs_high_30m_atr.weight` = 0, `failed` = [intraday.last_vs_high_30m_atr], `minute` = 320, `strategy` = range_break_long, `symbol` = 14 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.last_vs_high_30m_atr.missing` = false, `evidence.intraday.last_vs_high_30m_atr.norm` = –, `evidence.intraday.last_vs_high_30m_atr.note` = >= -0.3: fail, `evidence.intraday.last_vs_high_30m_atr.value` = -0.5543, `evidence.intraday.last_vs_high_30m_atr.weight` = 0, `failed` = [intraday.last_vs_high_30m_atr], `minute` = 320, `strategy` = range_break_long, `symbol` = 14 | pass | Every other forming and setup condition of range_break_long passes; intraday.last_vs_high_30m_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_break_long passes; intraday.last_vs_high_30m_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_break_cond_last_vs_high_30m_atr end -->

<!-- case:playbook.range_break_cond_p_trend_up begin -->
### `playbook.range_break_cond_p_trend_up`

**range_break_long: the setup nearly forms but the trend-up day-type probability fails**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_cond_p_trend_up.toml`

**Setup:** A natural session: seed 2, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_break_long on symbol 17 at 14:10.

```bash
artha case run playbook.range_break_cond_p_trend_up    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_cond_p_trend_up --dump abstention --symbol 17    # the rows behind them, as JSON lines
artha case run playbook.range_break_cond_p_trend_up --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:40 — abstention `no_setup` of `plunge_reclaim_long` on symbol 17 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.9331 (in [0, 0.8]: fail)
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 17 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 11:00
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 17 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.3192 (in [0, 0.8]: fail); 7 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.4552 (>= 0.5: fail); day_type.p_trend_up = 0.0002 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.8296 (>= -0.3: fail)
- day 0 14:05 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: day_type.p_trend_up = 0.0003 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.6004 (>= -0.3: fail)
- day 0 14:10 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: day_type.p_trend_up = 0.0003 (>= 0.35: fail); 2 times, the last at day 0 14:55
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.6474 (>= 0.8: fail); intraday.higher_lows = 1 (>= 2: fail); day_type.p_trend_up = 0.0003 (>= 0.4: fail); intraday.vwap_dist_atr = 10.5898 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.112 (in [0.25, 0.6]: fail); 4 times, the last at day 0 14:55
- day 0 14:15 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.1881 (<= 2: fail); day_type.p_trend_up = 0.0003 (>= 0.35: fail)
- day 0 14:20 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.range_30m_atr = 2.2546 (<= 2: fail); day_type.p_trend_up = 0.0003 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.8249 (>= -0.3: fail); 3 times, the last at day 0 14:30
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.612 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0003 (>= 0.4: fail); intraday.vwap_dist_atr = 10.7387 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.168 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0016 (> 0: fail)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.491 (>= 0.5: fail); intraday.range_30m_atr = 2.2206 (<= 2: fail); day_type.p_trend_up = 0.0002 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.6654 (>= -0.3: fail); 2 times, the last at day 0 14:50
- day 0 15:25 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.ret_open_sigma = 0.835 (>= 1: fail); intraday.efficiency_30m = 0.3148 (>= 0.4: fail); day_type.p_trend_up = 0.0003 (>= 0.5: fail); intraday.rvol_tod = 0.4389 (>= 1: fail); 2 times, the last at day 0 15:35
- day 0 15:40 — abstention `no_setup` of `power_hour_long` on symbol 17 — failed: intraday.efficiency_30m = 0.3556 (>= 0.4: fail); day_type.p_trend_up = 0.0003 (>= 0.5: fail); intraday.rvol_tod = 0.4403 (>= 1: fail)

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = {absent: true}, `evidence.day_type.p_trend_up.note` = >= 0.35: fail, `evidence.day_type.p_trend_up.value` = 0.0003, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 280, `strategy` = range_break_long, `symbol` = 17 | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = –, `evidence.day_type.p_trend_up.note` = >= 0.35: fail, `evidence.day_type.p_trend_up.value` = 0.0003, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 280, `strategy` = range_break_long, `symbol` = 17 | pass | Every other forming and setup condition of range_break_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_break_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_break_cond_p_trend_up end -->

<!-- case:playbook.range_break_cond_range_30m_atr begin -->
### `playbook.range_break_cond_range_30m_atr`

**range_break_long: the setup nearly forms but the 30-minute range in ATRs fails**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_cond_range_30m_atr.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_break_long on symbol 14 at 14:00.

```bash
artha case run playbook.range_break_cond_range_30m_atr    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_cond_range_30m_atr --dump abstention --symbol 14    # the rows behind them, as JSON lines
artha case run playbook.range_break_cond_range_30m_atr --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:55 — plan 1 `orb_long` (real): entry stop_limit 49.56, stop 49.28, target 49.67, R/share 0.13, P(target) 0.4604 (uncalibrated), E[R net, lo] -0.6424; final status expired
- day 0 09:55 — sizing of plan 1: qty 202 = the smallest of risk 1304, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 09:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 09:55 — order 1 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 09:55 — order 2 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 09:55 — order 3 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
- day 0 10:15 — plan 2 `orb_long` (real): entry stop_limit 49.57, stop 49.28, target 49.67, R/share 0.13, P(target) 0.3975 (uncalibrated), E[R net, lo] -0.8379; final status expired
- day 0 10:15 — sizing of plan 2: qty 202 = the smallest of risk 1297, cash 2013, position cap 202, liquidity 10954, bucket 457 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 4 (entry) buy stop_limit (stop 49.41, limit 49.43) × 202: new → expired (plan expiry)
- day 0 10:15 — order 5 (stop_loss) sell stop at 49.28 × 202: held → cancelled (parent expired)
- day 0 10:15 — order 6 (take_profit) sell limit at 49.67 × 202: held → cancelled (parent expired)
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

**Every check of risk decision 1** (approved, day 0 09:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 49.41 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 202 | 0 | pass |
| 14 | `invalid_stop` | 13 | 3 | pass |
| 15 | `insufficient_cash` | 10030.7241 | 100000 | pass |
| 16 | `bucket_envelope` | 10030.7241 | 22727.2727 | pass |
| 17 | `position_cap` | 9980.82 | 10000 | pass |
| 18 | `symbol_concentration` | 9980.82 | 10000 | pass |
| 19 | `sector_cap` | 9980.82 | 30000 | pass |
| 20 | `gross_exposure` | 9980.82 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 38.6973 | 2000 | pass |
| 23 | `liquidity_cap` | 202 | 10954 | pass |
| 24 | `spread_wide` | 4.0355 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -335 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.range_30m_atr.missing` = false, `evidence.intraday.range_30m_atr.norm` = {absent: true}, `evidence.intraday.range_30m_atr.note` = <= 2: fail, `evidence.intraday.range_30m_atr.value` = 2.0907, `evidence.intraday.range_30m_atr.weight` = 0, `failed` = [intraday.range_30m_atr], `minute` = 270, `strategy` = range_break_long, `symbol` = 14 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.range_30m_atr.missing` = false, `evidence.intraday.range_30m_atr.norm` = –, `evidence.intraday.range_30m_atr.note` = <= 2: fail, `evidence.intraday.range_30m_atr.value` = 2.0907, `evidence.intraday.range_30m_atr.weight` = 0, `failed` = [intraday.range_30m_atr], `minute` = 270, `strategy` = range_break_long, `symbol` = 14 | pass | Every other forming and setup condition of range_break_long passes; intraday.range_30m_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_break_long passes; intraday.range_30m_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_break_cond_range_30m_atr end -->

<!-- case:playbook.range_break_cond_ret_open_sigma begin -->
### `playbook.range_break_cond_ret_open_sigma`

**range_break_long: the setup nearly forms but the return since the open in sigmas fails**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_cond_ret_open_sigma.toml`

**Setup:** A natural session: seed 3, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_break_long on symbol 15 at 14:35.

```bash
artha case run playbook.range_break_cond_ret_open_sigma    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_cond_ret_open_sigma --dump abstention --symbol 15    # the rows behind them, as JSON lines
artha case run playbook.range_break_cond_ret_open_sigma --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:35 — abstention `no_setup` of `range_break_long` on symbol 15 — failed: intraday.ret_open_sigma = 0.4089 (>= 0.5: fail)
- day 0 15:35 — abstention `no_setup` of `power_hour_long` on symbol 15 — failed: intraday.ret_open_sigma = 0.8144 (>= 1: fail); intraday.efficiency_30m = 0.1835 (>= 0.4: fail); day_type.p_trend_up = 0.4655 (>= 0.5: fail); intraday.rvol_tod = 0.8307 (>= 1: fail); 2 times, the last at day 0 15:40

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = {absent: true}, `evidence.intraday.ret_open_sigma.note` = >= 0.5: fail, `evidence.intraday.ret_open_sigma.value` = 0.4089, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 305, `strategy` = range_break_long, `symbol` = 15 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = –, `evidence.intraday.ret_open_sigma.note` = >= 0.5: fail, `evidence.intraday.ret_open_sigma.value` = 0.4089, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 305, `strategy` = range_break_long, `symbol` = 15 | pass | Every other forming and setup condition of range_break_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_break_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_break_cond_ret_open_sigma end -->

<!-- case:playbook.range_break_expired begin -->
### `playbook.range_break_expired`

**range_break_long proposes a plan that expires unentered**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_expired.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.46 (found by a search over dev-seed paths): a morning rise and an afternoon range the price does not leave in time.

![Scripted path of playbook.range_break_expired: price against minute of session, fills in red](../assets/cases/playbook.range_break_expired.svg)

```bash
artha case run playbook.range_break_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_expired --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.range_break_expired --keep    # store the run so the console can open it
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
| plan | `day_offset` = 0, `entry` = {limit: 51.24, trigger: 51.23, type: stop_limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.1, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 51.13, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.43 | `day_offset` = 0, `entry` = {limit: 51.24, trigger: 51.23, type: stop_limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.1, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 51.13, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.43 | pass | the range_break_long plan ends expired |

**Why:** The entry is not filled within expiry_min = 20 minutes; the plan ends expired.

<!-- case:playbook.range_break_expired end -->

<!-- case:playbook.range_break_session_end begin -->
### `playbook.range_break_session_end`

**range_break_long has no time stop of its own: its position is closed at flat_by**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_session_end.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.51 (found by a search over dev-seed paths): a morning rise, an afternoon range and a break that drifts sideways.

![Scripted path of playbook.range_break_session_end: price against minute of session, fills in red](../assets/cases/playbook.range_break_session_end.svg)

```bash
artha case run playbook.range_break_session_end    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_session_end --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.range_break_session_end --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.last_vs_high_30m_atr = -0.774 (>= -0.3: fail)
- day 0 14:05 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.263 (<= 2: fail)
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 3 — failed: intraday.range_30m_atr = 2.1727 (<= 2: fail); intraday.last_vs_high_30m_atr = -0.6685 (>= -0.3: fail)
- day 0 14:50 — plan 1 `range_break_long` (real): entry stop_limit 51.05, stop 50.92, target 51.34, R/share 0.14, P(target) 0.2773 (uncalibrated), E[R net, lo] -0.678; final status closed
- day 0 14:50 — sizing of plan 1: qty 195 = the smallest of risk 1247, cash 1948, position cap 195, liquidity 10495, bucket 265 (Kelly scale 1); binding bound position_cap
- day 0 14:50 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:50 — order 1 (entry) buy stop_limit (stop 51.06, limit 51.07) × 195: new → partially_filled → filled
- day 0 14:50 — order 2 (stop_loss) sell stop at 50.92 × 195: held → new → cancelled (exit: SessionEnd)
- day 0 14:50 — order 3 (take_profit) sell limit at 51.34 × 195: held → new → cancelled (exit: SessionEnd)
- day 0 14:50 — ledger `reserve`: reserved 9958.65; balances after: settled 100000, unsettled 0, reserved 9958.65
- day 0 14:52 — fill of order 1 (entry): buy × 135 at 51.06 (reference 51.045, slippage 2.9386 bp, fees 0); its bar 14:51–14:52: open 51.06, high 51.06, low 51.05, close 51.05, volume 1359
- day 0 14:52 — ledger `release`: reserved -6894.45; balances after: settled 100000, unsettled 0, reserved 3064.2
- day 0 14:52 — ledger `buy`: settled -6893.1; balances after: settled 93106.9, unsettled 0, reserved 3064.2
- day 0 14:53 — fill of order 1 (entry): buy × 60 at 51.06 (reference 51.045, slippage 2.9386 bp, fees 0); its bar 14:52–14:53: open 51.05, high 51.06, low 51.05, close 51.06, volume 9985
- day 0 14:53 — ledger `release`: reserved -3064.2; balances after: settled 93106.9, unsettled 0, reserved 0
- day 0 14:53 — ledger `buy`: settled -3063.6; balances after: settled 90043.3, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 4 (exit) sell market × 195: new → filled
- day 0 15:51 — fill of order 4 (exit): sell × 195 at 51.22 (reference 51.225, slippage 0.9761 bp, fees 0.31); its bar 15:50–15:51: open 51.22, high 51.23, low 51.22, close 51.22, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 9987.59, settles on 2025-01-03; balances after: settled 90043.3, unsettled 9987.59, reserved 0
- day 0 15:51 — trade closed by session_end: 195 shares, entry 51.06, exit 51.22, net 30.89, R 1.1315

**Every check of risk decision 1** (approved, day 0 14:50, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 51.06 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 195 | 0 | pass |
| 14 | `invalid_stop` | 14 | 3 | pass |
| 15 | `insufficient_cash` | 10006.4835 | 100000 | pass |
| 16 | `bucket_envelope` | 10006.4835 | 13636.3636 | pass |
| 17 | `position_cap` | 9956.7 | 10000 | pass |
| 18 | `symbol_concentration` | 9956.7 | 10000 | pass |
| 19 | `sector_cap` | 9956.7 | 30000 | pass |
| 20 | `gross_exposure` | 9956.7 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 39.0805 | 2000 | pass |
| 23 | `liquidity_cap` | 195 | 49902 | pass |
| 24 | `spread_wide` | 5.8772 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -40 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 51.07, trigger: 51.06, type: stop_limit}, `id` = 1, `minute` = 320, `r_per_share` = 0.14, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 50.92, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.34 | `day_offset` = 0, `entry` = {limit: 51.07, trigger: 51.06, type: stop_limit}, `id` = 1, `minute` = 320, `r_per_share` = 0.14, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 50.92, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.34 | pass | the range_break_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 322, `entry_px` = 51.06, `exit` = session_end, `exit_px` = 51.22, `minute` = 381, `qty` = 195, `r` = 1.1315, `strategy` = range_break_long, `symbol` = 3 | `day_offset` = 0, `entry_minute` = 322, `entry_px` = 51.06, `exit` = session_end, `exit_px` = 51.22, `minute` = 381, `qty` = 195, `r` = 1.1315, `strategy` = range_break_long, `symbol` = 3 | pass | the trade exits by session_end |

**Why:** range_break_long sets no time_stop_min, so its time stop is flat_by and the exit reason is session_end. This case stands for the playbook's time stop (see contract-changes.md).

<!-- case:playbook.range_break_session_end end -->

<!-- case:playbook.range_break_stop begin -->
### `playbook.range_break_stop`

**range_break_long enters and stops out**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_stop.toml`

**Setup:** A natural session: seed 17, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 5.

```bash
artha case run playbook.range_break_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_stop --dump plan --symbol 5    # the rows behind them, as JSON lines
artha case run playbook.range_break_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.2876 (>= 1.5: fail); 2 times, the last at day 0 09:55
- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.3433 (>= 0.35: fail); day_type.p_spike_fade = 0.4888 (<= 0.35: fail)
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.4741 (>= 1.5: fail); day_type.p_trend_up = 0.3346 (>= 0.35: fail); day_type.p_spike_fade = 0.5297 (<= 0.35: fail); 3 times, the last at day 0 10:15
- day 0 10:20 — abstention `no_setup` of `orb_long` on symbol 5 — failed: intraday.rvol_tod = 1.4002 (>= 1.5: fail); day_type.p_spike_fade = 0.4709 (<= 0.35: fail); 2 times, the last at day 0 10:25
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.4544 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0882 (in [0.25, 0.6]: fail); 9 times, the last at day 0 14:00
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.955 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1034 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0026 (> 0: fail); 7 times, the last at day 0 14:55
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.9976 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0021 (> 0: fail)
- day 0 14:05 — plan 1 `range_break_long` (real): entry stop_limit 46.91, stop 46.71, target 47.37, R/share 0.22, P(target) 0.3411 (uncalibrated), E[R net, lo] -0.5446; final status closed
- day 0 14:05 — sizing of plan 1: qty 213 = the smallest of risk 873, cash 2120, position cap 213, liquidity 23186, bucket 289 (Kelly scale 1); binding bound position_cap
- day 0 14:05 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:05 — order 1 (entry) buy stop_limit (stop 46.93, limit 46.94) × 213: new → filled
- day 0 14:05 — order 2 (stop_loss) sell stop at 46.71 × 213: held → new → filled
- day 0 14:05 — order 3 (take_profit) sell limit at 47.37 × 213: held → new → cancelled (oco: stop triggered)
- day 0 14:09 — fill of order 1 (entry): buy × 213 at 46.94 (reference 46.915, slippage 5.3288 bp, fees 0)
- day 0 14:09 — ledger `release`: reserved -9998.22; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:09 — ledger `buy`: settled -9998.22; balances after: settled 90001.78, unsettled 0, reserved 0
- day 0 14:15 — fill of order 2 (stop_loss): sell × 213 at 46.71 (reference 46.71, slippage 0 bp, fees 0.3119)
- day 0 14:15 — ledger `sell`: unsettled 9948.9181, settles on 2025-01-03; balances after: settled 86499.49, unsettled 9948.9181, reserved 0
- day 0 14:15 — trade closed by stop: 213 shares, entry 46.94, exit 46.71, net -49.3019, R -1.0521
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0 (>= 0.4: fail); day_type.p_trend_up = 0.495 (>= 0.5: fail); 3 times, the last at day 0 15:10
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 5 — failed: intraday.efficiency_30m = 0 (>= 0.4: fail); 4 times, the last at day 0 15:30
- day 0 15:35 — plan 4 `power_hour_long` (real): entry limit 47.47, stop 47.31, target 47.73, R/share 0.17, P(target) 0.2415 (uncalibrated), E[R net, lo] -0.6979; final status closed
- day 0 15:35 — sizing of plan 4: qty 190 = the smallest of risk 1099, cash 1812, position cap 210, liquidity 22775, bucket 190 (Kelly scale 1); binding bound bucket
- day 0 15:35 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 0 15:35 — order 7 (entry) buy limit at 47.48 × 190: new → filled
- day 0 15:35 — order 8 (stop_loss) sell stop at 47.31 × 190: held → new → cancelled (exit: SessionEnd)
- day 0 15:35 — order 9 (take_profit) sell limit at 47.73 × 190: held → new → cancelled (exit: SessionEnd)
- day 0 15:36 — fill of order 7 (entry): buy × 190 at 47.46 (reference 47.47, slippage -2.1066 bp, fees 0)
- day 0 15:36 — ledger `release`: reserved -9021.2; balances after: settled 86499.49, unsettled 13467.1684, reserved 0
- day 0 15:36 — ledger `buy`: settled -9017.4; balances after: settled 77482.09, unsettled 13467.1684, reserved 0
- day 0 15:50 — risk decision 5 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 10 (exit) sell market × 190: new → filled
- day 0 15:51 — fill of order 10 (exit): sell × 190 at 47.61 (reference 47.64, slippage 6.2972 bp, fees 0.283)
- day 0 15:51 — ledger `sell`: unsettled 9045.617, settles on 2025-01-03; balances after: settled 77482.09, unsettled 22512.7854, reserved 0
- day 0 15:51 — trade closed by session_end: 190 shares, entry 47.46, exit 47.61, net 28.217, R 0.8736

**Every check of risk decision 1** (approved, day 0 14:05, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 46.93 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 213 | 0 | pass |
| 14 | `invalid_stop` | 22 | 3 | pass |
| 15 | `insufficient_cash` | 10046.0704 | 100000 | pass |
| 16 | `bucket_envelope` | 10046.0704 | 13636.3636 | pass |
| 17 | `position_cap` | 9996.09 | 10000 | pass |
| 18 | `symbol_concentration` | 9996.09 | 10000 | pass |
| 19 | `sector_cap` | 9996.09 | 30000 | pass |
| 20 | `gross_exposure` | 9996.09 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 60.9491 | 2000 | pass |
| 23 | `liquidity_cap` | 213 | 35243 | pass |
| 24 | `spread_wide` | 6.3945 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -85 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 46.94, trigger: 46.93, type: stop_limit}, `id` = 1, `minute` = 275, `r_per_share` = 0.22, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 46.71, `strategy` = range_break_long, `symbol` = 5, `target_px` = 47.37 | `day_offset` = 0, `entry` = {limit: 46.94, trigger: 46.93, type: stop_limit}, `id` = 1, `minute` = 275, `r_per_share` = 0.22, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 46.71, `strategy` = range_break_long, `symbol` = 5, `target_px` = 47.37 | pass | the range_break_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 279, `entry_px` = 46.94, `exit` = stop, `exit_px` = 46.71, `minute` = 285, `qty` = 213, `r` = -1.0521, `strategy` = range_break_long, `symbol` = 5 | `day_offset` = 0, `entry_minute` = 279, `entry_px` = 46.94, `exit` = stop, `exit_px` = 46.71, `minute` = 285, `qty` = 213, `r` = -1.0521, `strategy` = range_break_long, `symbol` = 5 | pass | the trade exits by stop |

**Why:** The break fails and the price falls through the 0.2 ATR stop below the range.

<!-- case:playbook.range_break_stop end -->

<!-- case:playbook.range_break_superseded begin -->
### `playbook.range_break_superseded`

**A working range_break_long plan is superseded by a newer plan on the same symbol**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_superseded.toml`

**Setup:** A natural session: seed 40, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 4.

```bash
artha case run playbook.range_break_superseded    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_superseded --dump plan --symbol 4    # the rows behind them, as JSON lines
artha case run playbook.range_break_superseded --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7625 (>= 0.8: fail); intraday.above_vwap_frac = 0.6 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.655 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0909 (in [0.25, 0.6]: fail); 2 times, the last at day 0 10:50
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7619 (>= 0.8: fail); intraday.above_vwap_frac = 0.6267 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.5471 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0909 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 0 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.above_vwap_frac = 0.6706 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 6.2211 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0152 (in [0.25, 0.6]: fail)
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.above_vwap_frac = 0.6889 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.8488 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0735 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0004 (> 0: fail)
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.7142 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.6425 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2029 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0015 (> 0: fail)
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.4581 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0725 (in [0.25, 0.6]: fail); 3 times, the last at day 0 14:55
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.937 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0685 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0002 (> 0: fail); 2 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3963 (>= 0.4: fail); intraday.vwap_dist_atr = 3.088 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:10
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3827 (>= 0.4: fail); intraday.vwap_dist_atr = 2.7343 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0005 (> 0: fail); 2 times, the last at day 0 14:15
- day 0 14:10 — plan 7 `range_break_long` (shadow): entry stop_limit 54.97, stop 54.9, target 55.2, R/share 0.1, P(target) 0.3806 (uncalibrated), E[R net, lo] -1.2691; final status superseded
- day 0 14:10 — abstention `costs_exceed_edge` of `range_break_long` on symbol 4 — failed: outcome.exp_r_net_lo = -1.2691 (>= -1: fail)
- day 0 14:15 — plan 8 `range_break_long` (real): entry stop_limit 54.97, stop 54.86, target 55.28, R/share 0.14, P(target) 0.3376 (uncalibrated), E[R net, lo] -0.9699; final status closed
- day 0 14:15 — sizing of plan 8: qty 181 = the smallest of risk 1153, cash 1631, position cap 181, liquidity 6274, bucket 246 (Kelly scale 1); binding bound position_cap
- day 0 14:15 — risk decision 7 on a plan subject: approved, all 27 checks passed
- day 0 14:15 — order 4 (entry) buy stop_limit (stop 55, limit 55.01) × 181: new → partially_filled → filled
- day 0 14:15 — order 5 (stop_loss) sell stop at 54.86 × 0: held → new → cancelled (oco)
- day 0 14:15 — order 6 (take_profit) sell limit at 55.28 × 181: held → new → filled
- day 0 14:18 — fill of order 4 (entry): buy × 160 at 54.99 (reference 54.965, slippage 4.5483 bp, fees 0)
- day 0 14:18 — ledger `release`: reserved -8801.6; balances after: settled 90173.92, unsettled 9890.5971, reserved 1155.21
- day 0 14:18 — ledger `buy`: settled -8798.4; balances after: settled 81375.52, unsettled 9890.5971, reserved 1155.21
- day 0 14:19 — fill of order 4 (entry): buy × 21 at 55.01 (reference 54.965, slippage 8.187 bp, fees 0)
- day 0 14:19 — ledger `release`: reserved -1155.21; balances after: settled 81375.52, unsettled 9890.5971, reserved 0
- day 0 14:19 — ledger `buy`: settled -1155.21; balances after: settled 80220.31, unsettled 9890.5971, reserved 0
- day 0 14:54 — fill of order 6 (take_profit): sell × 181 at 55.28 (reference 55.28, slippage 0 bp, fees 0.3082)
- day 0 14:54 — ledger `sell`: unsettled 10005.3718, settles on 2025-01-03; balances after: settled 80220.31, unsettled 19895.9689, reserved 0
- day 0 14:54 — trade closed by target: 181 shares, entry 54.9923, exit 55.28, net 51.7618, R 2.0427
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 4 — failed: intraday.rvol_tod = 0.8081 (>= 1: fail); 5 times, the last at day 0 15:20
- day 0 15:25 — abstention `no_setup` of `power_hour_long` on symbol 4 — failed: intraday.efficiency_30m = 0.375 (>= 0.4: fail); intraday.rvol_tod = 0.7935 (>= 1: fail); 4 times, the last at day 0 15:40

**Every check of risk decision 7** (approved, day 0 14:15, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | -0.0006 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 55 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 181 | 0 | pass |
| 14 | `invalid_stop` | 14 | 3 | pass |
| 15 | `insufficient_cash` | 10004.775 | 90173.92 | pass |
| 16 | `bucket_envelope` | 10004.775 | 13636.3636 | pass |
| 17 | `position_cap` | 9955 | 10000 | pass |
| 18 | `symbol_concentration` | 9955 | 10006.4517 | pass |
| 19 | `sector_cap` | 9955 | 30019.3551 | pass |
| 20 | `gross_exposure` | 9955 | 70045.1619 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 39.2394 | 2001.2903 | pass |
| 23 | `liquidity_cap` | 181 | 14443 | pass |
| 24 | `spread_wide` | 5.458 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -75 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {limit: 55.01, trigger: 55, type: stop_limit}, `id` = 7, `minute` = 280, `r_per_share` = 0.1, `reason` = superseded by plan 8, `status` = superseded, `statuses` = [shadow, superseded], `stop_px` = 54.9, `strategy` = range_break_long, `symbol` = 4, `target_px` = 55.2 | `day_offset` = 0, `entry` = {limit: 55.01, trigger: 55, type: stop_limit}, `id` = 7, `minute` = 280, `r_per_share` = 0.1, `reason` = superseded by plan 8, `status` = superseded, `statuses` = [shadow, superseded], `stop_px` = 54.9, `strategy` = range_break_long, `symbol` = 4, `target_px` = 55.2 | pass | the range_break_long plan ends superseded |

**Why:** A later scan proposes a new range_break_long plan on the same symbol before the first one's entry filled; the older plan is superseded.

<!-- case:playbook.range_break_superseded end -->

<!-- case:playbook.range_break_target begin -->
### `playbook.range_break_target`

**range_break_long breaks out of an afternoon range and reaches its target**

**Shows:** [docs/08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon](../08-strategies-and-plans.md#45-range_break_long--afternoon-range-break-afternoon) · **Level:** run · **Case file:** `cases/playbook/range_break_target.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight range through the early afternoon, then a break upward.

![Scripted path of playbook.range_break_target: price against minute of session, fills in red](../assets/cases/playbook.range_break_target.svg)

```bash
artha case run playbook.range_break_target    # the expectations, pass or fail, and the output hash
artha case run playbook.range_break_target --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.range_break_target --keep    # store the run so the console can open it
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
| plan | `day_offset` = 0, `entry` = {limit: 51.23, trigger: 51.22, type: stop_limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.09, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 51.13, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.4 | `day_offset` = 0, `entry` = {limit: 51.23, trigger: 51.22, type: stop_limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.09, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 51.13, `strategy` = range_break_long, `symbol` = 3, `target_px` = 51.4 | pass | the range_break_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 295, `entry_px` = 51.23, `exit` = target, `exit_px` = 51.4, `minute` = 306, `qty` = 195, `r` = 1.8712, `strategy` = range_break_long, `symbol` = 3 | `day_offset` = 0, `entry_minute` = 295, `entry_px` = 51.23, `exit` = target, `exit_px` = 51.4, `minute` = 306, `qty` = 195, `r` = 1.8712, `strategy` = range_break_long, `symbol` = 3 | pass | the trade exits by target |

**Why:** After 14:00 the price sits at the top of a tight 30-minute range above VWAP; the plan's entry fills and the 2R target is reached.

<!-- case:playbook.range_break_target end -->

<!-- case:playbook.range_revert_cond_adx_5m begin -->
### `playbook.range_revert_cond_adx_5m`

**range_revert_long: the setup nearly forms but the 5-minute ADX ceiling fails**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_cond_adx_5m.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_revert_long on symbol 4 at 11:30 on session 2.

```bash
artha case run playbook.range_revert_cond_adx_5m    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_cond_adx_5m --dump abstention --symbol 4    # the rows behind them, as JSON lines
artha case run playbook.range_revert_cond_adx_5m --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.0368 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0254 (in [0.25, 0.6]: fail); 2 times, the last at day 0 10:40
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.6164 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0543 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 2 times, the last at day 0 10:45
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3854 (>= 0.4: fail); intraday.vwap_dist_atr = 3.3523 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1196 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0012 (> 0: fail); 5 times, the last at day 0 11:10
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2893 (>= 0.4: fail); intraday.vwap_dist_atr = 1.4886 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0017 (> 0: fail)
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2227 (>= 0.4: fail); intraday.ret_5m = -0.0045 (> 0: fail); 2 times, the last at day 0 11:25
- day 1 11:30 — abstention `no_setup` of `range_revert_long` on symbol 4 — failed: intraday.adx_5m = 42.6413 (< 18: fail); 19 times, the last at day 1 13:25
- day 1 12:10 — abstention `no_setup` of `range_revert_long` on symbol 4 — failed: intraday.adx_5m = 44.1299 (< 18: fail); intraday.range_pos = 0.2985 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.1363 (>= 4: fail); 2 times, the last at day 1 12:30

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 1, `evidence.intraday.adx_5m.missing` = false, `evidence.intraday.adx_5m.norm` = {absent: true}, `evidence.intraday.adx_5m.note` = < 18: fail, `evidence.intraday.adx_5m.value` = 42.6413, `evidence.intraday.adx_5m.weight` = 0, `failed` = [intraday.adx_5m], `minute` = 120, `strategy` = range_revert_long, `symbol` = 4 | `code` = no_setup, `day_offset` = 1, `evidence.intraday.adx_5m.missing` = false, `evidence.intraday.adx_5m.norm` = –, `evidence.intraday.adx_5m.note` = < 18: fail, `evidence.intraday.adx_5m.value` = 42.6413, `evidence.intraday.adx_5m.weight` = 0, `failed` = [intraday.adx_5m], `minute` = 120, `strategy` = range_revert_long, `symbol` = 4 | pass | Every other forming and setup condition of range_revert_long passes; intraday.adx_5m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_revert_long passes; intraday.adx_5m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_revert_cond_adx_5m end -->

<!-- case:playbook.range_revert_cond_p_range begin -->
### `playbook.range_revert_cond_p_range`

**range_revert_long: the setup nearly forms but the range-day probability fails**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_cond_p_range.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_revert_long on symbol 2 at 12:55.

```bash
artha case run playbook.range_revert_cond_p_range    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_cond_p_range --dump abstention --symbol 2    # the rows behind them, as JSON lines
artha case run playbook.range_revert_cond_p_range --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 2 — failed: intraday.rvol_tod = 1.2882 (>= 1.5: fail); 5 times, the last at day 0 10:25
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.7119 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.1101 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1369 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail)
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 2 — failed: intraday.ret_open_sigma = 0.6188 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.3371 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0012 (> 0: fail)
- day 0 12:40 — abstention `no_setup` of `range_revert_long` on symbol 2 — failed: day_type.p_range = 0.466 (>= 0.55: fail); intraday.range_pos = 0.2574 (<= 0.2: fail); plan.vwap_room_cost_multiple = 3.0456 (>= 4: fail); 5 times, the last at day 0 13:20
- day 0 12:55 — abstention `no_setup` of `range_revert_long` on symbol 2 — failed: day_type.p_range = 0.4791 (>= 0.55: fail); 4 times, the last at day 0 13:25

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_range.missing` = false, `evidence.day_type.p_range.norm` = {absent: true}, `evidence.day_type.p_range.note` = >= 0.55: fail, `evidence.day_type.p_range.value` = 0.4791, `evidence.day_type.p_range.weight` = 0, `failed` = [day_type.p_range], `minute` = 205, `strategy` = range_revert_long, `symbol` = 2 | `code` = no_setup, `day_offset` = 0, `evidence.day_type.p_range.missing` = false, `evidence.day_type.p_range.norm` = –, `evidence.day_type.p_range.note` = >= 0.55: fail, `evidence.day_type.p_range.value` = 0.4791, `evidence.day_type.p_range.weight` = 0, `failed` = [day_type.p_range], `minute` = 205, `strategy` = range_revert_long, `symbol` = 2 | pass | Every other forming and setup condition of range_revert_long passes; day_type.p_range fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_revert_long passes; day_type.p_range fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_revert_cond_p_range end -->

<!-- case:playbook.range_revert_cond_range_pos begin -->
### `playbook.range_revert_cond_range_pos`

**range_revert_long: the setup nearly forms but the position in the day's range fails**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_cond_range_pos.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_revert_long on symbol 13 at 12:10 on session 2.

```bash
artha case run playbook.range_revert_cond_range_pos    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_cond_range_pos --dump abstention --symbol 13    # the rows behind them, as JSON lines
artha case run playbook.range_revert_cond_range_pos --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 11:30 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.adx_5m = 20.6585 (< 18: fail); intraday.range_pos = 0.2782 (<= 0.2: fail); 2 times, the last at day 1 11:40
- day 1 11:35 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.adx_5m = 20.2344 (< 18: fail)
- day 1 12:10 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.range_pos = 0.2506 (<= 0.2: fail)
- day 1 12:15 — plan 4 `range_revert_long` (real): entry limit 352.25, stop 351.22, target 353.59, R/share 1.03, P(target) 0.4058 (uncalibrated), E[R net, lo] -0.6655; final status closed
- day 1 12:15 — sizing of plan 4: qty 25 = the smallest of risk 205, cash 282, position cap 28, liquidity 55257, bucket 25 (Kelly scale 1); binding bound bucket
- day 1 12:15 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 1 12:15 — order 10 (entry) buy limit at 352.25 × 25: new → filled
- day 1 12:15 — order 11 (stop_loss) sell stop at 351.22 × 25: held → new → filled
- day 1 12:15 — order 12 (take_profit) sell limit at 353.59 × 25: held → new → cancelled (oco: stop triggered)
- day 1 12:16 — fill of order 10 (entry): buy × 25 at 352.21 (reference 352.25, slippage -1.1356 bp, fees 0)
- day 1 12:16 — ledger `release`: reserved -8806.25; balances after: settled 100074.9079, unsettled 0, reserved 0
- day 1 12:16 — ledger `buy`: settled -8805.25; balances after: settled 91269.6579, unsettled 0, reserved 0
- day 1 13:03 — fill of order 11 (stop_loss): sell × 25 at 351.2 (reference 351.22, slippage 0.5694 bp, fees 0.2482)
- day 1 13:03 — ledger `sell`: unsettled 8779.7518, settles on 2025-01-06; balances after: settled 91269.6579, unsettled 8779.7518, reserved 0
- day 1 13:03 — trade closed by stop: 25 shares, entry 352.21, exit 351.2, net -25.4982, R -0.9902

**Every check of risk decision 4** (approved, day 1 12:15, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 352.25 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 25 | 0 | pass |
| 14 | `invalid_stop` | 103 | 3 | pass |
| 15 | `insufficient_cash` | 8850.2812 | 100074.9079 | pass |
| 16 | `bucket_envelope` | 8850.2812 | 9097.7189 | pass |
| 17 | `position_cap` | 8806.25 | 10007.4908 | pass |
| 18 | `symbol_concentration` | 8806.25 | 10007.4908 | pass |
| 19 | `sector_cap` | 8806.25 | 30022.4724 | pass |
| 20 | `gross_exposure` | 8806.25 | 70052.4356 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 30.4171 | 2001.4982 | pass |
| 23 | `liquidity_cap` | 25 | 110351 | pass |
| 24 | `spread_wide` | 1.7033 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -205 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 1, `evidence.intraday.range_pos.missing` = false, `evidence.intraday.range_pos.norm` = {absent: true}, `evidence.intraday.range_pos.note` = <= 0.2: fail, `evidence.intraday.range_pos.value` = 0.2506, `evidence.intraday.range_pos.weight` = 0, `failed` = [intraday.range_pos], `minute` = 160, `strategy` = range_revert_long, `symbol` = 13 | `code` = no_setup, `day_offset` = 1, `evidence.intraday.range_pos.missing` = false, `evidence.intraday.range_pos.norm` = –, `evidence.intraday.range_pos.note` = <= 0.2: fail, `evidence.intraday.range_pos.value` = 0.2506, `evidence.intraday.range_pos.weight` = 0, `failed` = [intraday.range_pos], `minute` = 160, `strategy` = range_revert_long, `symbol` = 13 | pass | Every other forming and setup condition of range_revert_long passes; intraday.range_pos fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_revert_long passes; intraday.range_pos fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_revert_cond_range_pos end -->

<!-- case:playbook.range_revert_cond_vwap_room_cost_multiple begin -->
### `playbook.range_revert_cond_vwap_room_cost_multiple`

**range_revert_long: the setup nearly forms but the room to VWAP in multiples of the cost fails**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_cond_vwap_room_cost_multiple.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows range_revert_long on symbol 1 at 11:45 on session 2.

```bash
artha case run playbook.range_revert_cond_vwap_room_cost_multiple    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_cond_vwap_room_cost_multiple --dump abstention --symbol 1    # the rows behind them, as JSON lines
artha case run playbook.range_revert_cond_vwap_room_cost_multiple --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 11:50 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: day_type.p_range = 0.4515 (>= 0.55: fail); intraday.range_pos = 0.2667 (<= 0.2: fail); plan.vwap_room_cost_multiple = 0.7575 (>= 4: fail); 2 times, the last at day 0 13:00
- day 1 11:40 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: intraday.range_pos = 0.2653 (<= 0.2: fail); plan.vwap_room_cost_multiple = 0.557 (>= 4: fail); 4 times, the last at day 1 12:30
- day 1 11:45 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: plan.vwap_room_cost_multiple = 1.0811 (>= 4: fail); 6 times, the last at day 1 12:55
- day 1 13:00 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: intraday.adx_5m = 19.2007 (< 18: fail); plan.vwap_room_cost_multiple = 2.4582 (>= 4: fail); 5 times, the last at day 1 13:20
- day 1 13:25 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: intraday.adx_5m = 24.5557 (< 18: fail); intraday.range_pos = 0.2368 (<= 0.2: fail); plan.vwap_room_cost_multiple = 1.7932 (>= 4: fail)

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 1, `evidence.plan.vwap_room_cost_multiple.missing` = false, `evidence.plan.vwap_room_cost_multiple.norm` = {absent: true}, `evidence.plan.vwap_room_cost_multiple.note` = >= 4: fail, `evidence.plan.vwap_room_cost_multiple.value` = 1.0811, `evidence.plan.vwap_room_cost_multiple.weight` = 0, `failed` = [plan.vwap_room_cost_multiple], `minute` = 135, `strategy` = range_revert_long, `symbol` = 1 | `code` = no_setup, `day_offset` = 1, `evidence.plan.vwap_room_cost_multiple.missing` = false, `evidence.plan.vwap_room_cost_multiple.norm` = –, `evidence.plan.vwap_room_cost_multiple.note` = >= 4: fail, `evidence.plan.vwap_room_cost_multiple.value` = 1.0811, `evidence.plan.vwap_room_cost_multiple.weight` = 0, `failed` = [plan.vwap_room_cost_multiple], `minute` = 135, `strategy` = range_revert_long, `symbol` = 1 | pass | Every other forming and setup condition of range_revert_long passes; plan.vwap_room_cost_multiple fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of range_revert_long passes; plan.vwap_room_cost_multiple fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.range_revert_cond_vwap_room_cost_multiple end -->

<!-- case:playbook.range_revert_expired begin -->
### `playbook.range_revert_expired`

**range_revert_long proposes a plan that expires unentered**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_expired.toml`

**Setup:** A natural session: seed 2, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows symbol 1 on session 2.

```bash
artha case run playbook.range_revert_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_expired --dump plan --symbol 1    # the rows behind them, as JSON lines
artha case run playbook.range_revert_expired --keep    # store the run so the console can open it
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
| plan | `day_offset` = 1, `entry` = {px: 93.35, type: limit}, `id` = 3, `minute` = 145, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 93.1, `strategy` = range_revert_long, `symbol` = 1, `target_px` = 93.7 | `day_offset` = 1, `entry` = {px: 93.35, type: limit}, `id` = 3, `minute` = 145, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 93.1, `strategy` = range_revert_long, `symbol` = 1, `target_px` = 93.7 | pass | the plan expires unentered |

**Why:** range_revert_long ships disabled; its cases enable it. The limit entry is not reached within expiry_min = 10 minutes.

<!-- case:playbook.range_revert_expired end -->

<!-- case:playbook.range_revert_invalidated begin -->
### `playbook.range_revert_invalidated`

**range_revert_long enters and is closed when the ADX rises above 25 (invalidated)**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_invalidated.toml`

**Setup:** A natural session: seed 38, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows symbol 16 on session 2.

```bash
artha case run playbook.range_revert_invalidated    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_invalidated --dump plan --symbol 16    # the rows behind them, as JSON lines
artha case run playbook.range_revert_invalidated --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 11:50 — abstention `no_setup` of `range_revert_long` on symbol 16 — failed: intraday.range_pos = 0.2927 (<= 0.2: fail); 3 times, the last at day 1 12:00
- day 1 12:05 — plan 1 `range_revert_long` (real): entry limit 66.68, stop 66.35, target 67.13, R/share 0.33, P(target) 0.3967 (uncalibrated), E[R net, lo] -0.6672; final status closed
- day 1 12:05 — sizing of plan 1: qty 135 = the smallest of risk 609, cash 1492, position cap 149, liquidity 16893, bucket 135 (Kelly scale 1); binding bound bucket
- day 1 12:05 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 1 12:05 — order 1 (entry) buy limit at 66.68 × 135: new → filled
- day 1 12:05 — order 2 (stop_loss) sell stop at 66.35 × 135: held → new → cancelled (exit: Invalidated)
- day 1 12:05 — order 3 (take_profit) sell limit at 67.13 × 135: held → new → cancelled (exit: Invalidated)
- day 1 12:05 — ledger `reserve`: reserved 9001.8; balances after: settled 100000, unsettled 0, reserved 9001.8
- day 1 12:06 — fill of order 1 (entry): buy × 135 at 66.68 (reference 66.675, slippage 0.7499 bp, fees 0)
- day 1 12:06 — ledger `release`: reserved -9001.8; balances after: settled 100000, unsettled 0, reserved 0
- day 1 12:06 — ledger `buy`: settled -9001.8; balances after: settled 90998.2, unsettled 0, reserved 0
- day 1 12:41 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 1 12:41 — order 4 (exit) sell market × 135: new → filled
- day 1 12:42 — fill of order 4 (exit): sell × 135 at 66.52 (reference 66.545, slippage 3.7569 bp, fees 0.2721)
- day 1 12:42 — ledger `sell`: unsettled 8979.9279, settles on 2025-01-06; balances after: settled 90998.2, unsettled 8979.9279, reserved 0
- day 1 12:42 — trade closed by invalidated: 135 shares, entry 66.68, exit 66.52, net -21.8721, R -0.491
- day 1 12:45 — abstention `no_setup` of `range_revert_long` on symbol 16 — failed: intraday.adx_5m = 27.6064 (< 18: fail); 9 times, the last at day 1 13:25

**Every check of risk decision 1** (approved, day 1 12:05, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 66.68 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 135 | 0 | pass |
| 14 | `invalid_stop` | 33 | 3 | pass |
| 15 | `insufficient_cash` | 9046.809 | 100000 | pass |
| 16 | `bucket_envelope` | 9046.809 | 9090.9091 | pass |
| 17 | `position_cap` | 9001.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9001.8 | 10000 | pass |
| 19 | `sector_cap` | 9001.8 | 30000 | pass |
| 20 | `gross_exposure` | 9001.8 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 55.3369 | 2000 | pass |
| 23 | `liquidity_cap` | 135 | 39835 | pass |
| 24 | `spread_wide` | 4.4994 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -215 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 1, `entry` = {px: 66.68, type: limit}, `id` = 1, `minute` = 155, `r_per_share` = 0.33, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 66.35, `strategy` = range_revert_long, `symbol` = 16, `target_px` = 67.13 | `day_offset` = 1, `entry` = {px: 66.68, type: limit}, `id` = 1, `minute` = 155, `r_per_share` = 0.33, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 66.35, `strategy` = range_revert_long, `symbol` = 16, `target_px` = 67.13 | pass | the plan is entered and closed |
| trade | `day_offset` = 1, `entry_minute` = 156, `entry_px` = 66.68, `exit` = invalidated, `exit_px` = 66.52, `minute` = 192, `qty` = 135, `r` = -0.491, `strategy` = range_revert_long, `symbol` = 16 | `day_offset` = 1, `entry_minute` = 156, `entry_px` = 66.68, `exit` = invalidated, `exit_px` = 66.52, `minute` = 192, `qty` = 135, `r` = -0.491, `strategy` = range_revert_long, `symbol` = 16 | pass | the trade exits by invalidated |

**Why:** range_revert_long ships disabled; its cases enable it. After entry the 5-minute ADX rises above invalidation_adx = 25: the range has turned into a trend.

<!-- case:playbook.range_revert_invalidated end -->

<!-- case:playbook.range_revert_stop begin -->
### `playbook.range_revert_stop`

**range_revert_long enters and stops out**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_stop.toml`

**Setup:** A natural session: seed 1, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows symbol 13 on session 2.

```bash
artha case run playbook.range_revert_stop    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_stop --dump plan --symbol 13    # the rows behind them, as JSON lines
artha case run playbook.range_revert_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 11:30 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.adx_5m = 20.6585 (< 18: fail); intraday.range_pos = 0.2782 (<= 0.2: fail); 2 times, the last at day 1 11:40
- day 1 11:35 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.adx_5m = 20.2344 (< 18: fail)
- day 1 12:10 — abstention `no_setup` of `range_revert_long` on symbol 13 — failed: intraday.range_pos = 0.2506 (<= 0.2: fail)
- day 1 12:15 — plan 4 `range_revert_long` (real): entry limit 352.25, stop 351.22, target 353.59, R/share 1.03, P(target) 0.4058 (uncalibrated), E[R net, lo] -0.6655; final status closed
- day 1 12:15 — sizing of plan 4: qty 25 = the smallest of risk 205, cash 282, position cap 28, liquidity 55257, bucket 25 (Kelly scale 1); binding bound bucket
- day 1 12:15 — risk decision 4 on a plan subject: approved, all 27 checks passed
- day 1 12:15 — order 10 (entry) buy limit at 352.25 × 25: new → filled
- day 1 12:15 — order 11 (stop_loss) sell stop at 351.22 × 25: held → new → filled
- day 1 12:15 — order 12 (take_profit) sell limit at 353.59 × 25: held → new → cancelled (oco: stop triggered)
- day 1 12:16 — fill of order 10 (entry): buy × 25 at 352.21 (reference 352.25, slippage -1.1356 bp, fees 0)
- day 1 12:16 — ledger `release`: reserved -8806.25; balances after: settled 100074.9079, unsettled 0, reserved 0
- day 1 12:16 — ledger `buy`: settled -8805.25; balances after: settled 91269.6579, unsettled 0, reserved 0
- day 1 13:03 — fill of order 11 (stop_loss): sell × 25 at 351.2 (reference 351.22, slippage 0.5694 bp, fees 0.2482)
- day 1 13:03 — ledger `sell`: unsettled 8779.7518, settles on 2025-01-06; balances after: settled 91269.6579, unsettled 8779.7518, reserved 0
- day 1 13:03 — trade closed by stop: 25 shares, entry 352.21, exit 351.2, net -25.4982, R -0.9902

**Every check of risk decision 4** (approved, day 1 12:15, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 352.25 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 25 | 0 | pass |
| 14 | `invalid_stop` | 103 | 3 | pass |
| 15 | `insufficient_cash` | 8850.2812 | 100074.9079 | pass |
| 16 | `bucket_envelope` | 8850.2812 | 9097.7189 | pass |
| 17 | `position_cap` | 8806.25 | 10007.4908 | pass |
| 18 | `symbol_concentration` | 8806.25 | 10007.4908 | pass |
| 19 | `sector_cap` | 8806.25 | 30022.4724 | pass |
| 20 | `gross_exposure` | 8806.25 | 70052.4356 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 30.4171 | 2001.4982 | pass |
| 23 | `liquidity_cap` | 25 | 110351 | pass |
| 24 | `spread_wide` | 1.7033 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -205 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 1, `entry` = {px: 352.25, type: limit}, `id` = 4, `minute` = 165, `r_per_share` = 1.03, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 351.22, `strategy` = range_revert_long, `symbol` = 13, `target_px` = 353.59 | `day_offset` = 1, `entry` = {px: 352.25, type: limit}, `id` = 4, `minute` = 165, `r_per_share` = 1.03, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 351.22, `strategy` = range_revert_long, `symbol` = 13, `target_px` = 353.59 | pass | the plan is entered and closed |
| trade | `day_offset` = 1, `entry_minute` = 166, `entry_px` = 352.21, `exit` = stop, `exit_px` = 351.2, `minute` = 213, `qty` = 25, `r` = -0.9902, `strategy` = range_revert_long, `symbol` = 13 | `day_offset` = 1, `entry_minute` = 166, `entry_px` = 352.21, `exit` = stop, `exit_px` = 351.2, `minute` = 213, `qty` = 25, `r` = -0.9902, `strategy` = range_revert_long, `symbol` = 13 | pass | the trade exits by stop |

**Why:** range_revert_long ships disabled; its cases enable it. The range breaks down through the stop 0.6 ATR below the day's low.

<!-- case:playbook.range_revert_stop end -->

<!-- case:playbook.range_revert_target begin -->
### `playbook.range_revert_target`

**range_revert_long buys low in a range and reaches VWAP**

**Shows:** [docs/08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default](../08-strategies-and-plans.md#44-range_revert_long--range-reversion-midday--disabled-by-default) · **Level:** run · **Case file:** `cases/playbook/range_revert_target.toml`

**Setup:** A natural session: seed 2, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows symbol 12 on session 2.

```bash
artha case run playbook.range_revert_target    # the expectations, pass or fail, and the output hash
artha case run playbook.range_revert_target --dump plan --symbol 12    # the rows behind them, as JSON lines
artha case run playbook.range_revert_target --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 12:05 — plan 4 `range_revert_long` (real): entry limit 145.19, stop 144.87, target 145.75, R/share 0.32, P(target) 0.3606 (uncalibrated), E[R net, lo] -0.9848; final status closed
- day 1 12:05 — sizing of plan 4: qty 62 = the smallest of risk 553, cash 685, position cap 68, liquidity 12473, bucket 62 (Kelly scale 1); binding bound bucket
- day 1 12:05 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 1 12:05 — order 4 (entry) buy limit at 145.19 × 62: new → filled
- day 1 12:05 — order 5 (stop_loss) sell stop at 144.87 × 0: held → new → cancelled (oco)
- day 1 12:05 — order 6 (take_profit) sell limit at 145.75 × 62: held → new → filled
- day 1 12:07 — fill of order 4 (entry): buy × 62 at 145.19 (reference 145.185, slippage 0.3444 bp, fees 0)
- day 1 12:07 — ledger `release`: reserved -9001.78; balances after: settled 100000, unsettled 0, reserved 0
- day 1 12:07 — ledger `buy`: settled -9001.78; balances after: settled 90998.22, unsettled 0, reserved 0
- day 1 12:50 — fill of order 6 (take_profit): sell × 62 at 145.75 (reference 145.75, slippage 0 bp, fees 0.2615)
- day 1 12:50 — ledger `sell`: unsettled 9036.2385, settles on 2025-01-06; balances after: settled 90998.22, unsettled 9036.2385, reserved 0
- day 1 12:50 — trade closed by target: 62 shares, entry 145.19, exit 145.75, net 34.4585, R 1.7368

**Every check of risk decision 2** (approved, day 1 12:05, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 145.19 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 62 | 0 | pass |
| 14 | `invalid_stop` | 32 | 3 | pass |
| 15 | `insufficient_cash` | 9046.7889 | 100000 | pass |
| 16 | `bucket_envelope` | 9046.7889 | 9090.9091 | pass |
| 17 | `position_cap` | 9001.78 | 10000 | pass |
| 18 | `symbol_concentration` | 9001.78 | 10000 | pass |
| 19 | `sector_cap` | 9001.78 | 30000 | pass |
| 20 | `gross_exposure` | 9001.78 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 27.9988 | 2000 | pass |
| 23 | `liquidity_cap` | 62 | 16962 | pass |
| 24 | `spread_wide` | 3.4439 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -215 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 1, `entry` = {px: 145.19, type: limit}, `id` = 4, `minute` = 155, `r_per_share` = 0.32, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 144.87, `strategy` = range_revert_long, `symbol` = 12, `target_px` = 145.75 | `day_offset` = 1, `entry` = {px: 145.19, type: limit}, `id` = 4, `minute` = 155, `r_per_share` = 0.32, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 144.87, `strategy` = range_revert_long, `symbol` = 12, `target_px` = 145.75 | pass | the plan is entered and closed |
| trade | `day_offset` = 1, `entry_minute` = 157, `entry_px` = 145.19, `exit` = target, `exit_px` = 145.75, `minute` = 200, `qty` = 62, `r` = 1.7368, `strategy` = range_revert_long, `symbol` = 12 | `day_offset` = 1, `entry_minute` = 157, `entry_px` = 145.19, `exit` = target, `exit_px` = 145.75, `minute` = 200, `qty` = 62, `r` = 1.7368, `strategy` = range_revert_long, `symbol` = 12 | pass | the trade exits by target |

**Why:** range_revert_long ships disabled; its cases enable it. On a range day with a low ADX the price sits in the bottom fifth of the day's range with room to VWAP; the limit entry fills and the target at VWAP is reached.

<!-- case:playbook.range_revert_target end -->

<!-- case:playbook.vwap_pullback_cond_p_trend_up begin -->
### `playbook.vwap_pullback_cond_p_trend_up`

**vwap_pullback_long: the setup nearly forms but the trend-up day-type probability fails**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_cond_p_trend_up.toml`

**Setup:** A natural session: seed 15, a 20-symbol universe, 2 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows vwap_pullback_long on symbol 16 at 14:55 on session 2.

```bash
artha case run playbook.vwap_pullback_cond_p_trend_up    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_cond_p_trend_up --dump abstention --symbol 16    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_cond_p_trend_up --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 13:15 — abstention `no_setup` of `range_revert_long` on symbol 16 — failed: day_type.p_range = 0.4846 (>= 0.55: fail); intraday.adx_5m = 19.5969 (< 18: fail); plan.vwap_room_cost_multiple = 3.1263 (>= 4: fail)
- day 1 14:00 — abstention `no_setup` of `range_break_long` on symbol 16 — failed: day_type.p_trend_up = 0.1684 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -1.3064 (>= -0.3: fail); 2 times, the last at day 1 14:15
- day 1 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.1684 (>= 0.4: fail); intraday.vwap_dist_atr = 2.3589 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1987 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0031 (> 0: fail); 3 times, the last at day 1 14:35
- day 1 14:05 — abstention `no_setup` of `range_break_long` on symbol 16 — failed: intraday.range_30m_atr = 2.0316 (<= 2: fail); day_type.p_trend_up = 0.1817 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.8595 (>= -0.3: fail); 3 times, the last at day 1 14:20
- day 1 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.1817 (>= 0.4: fail); intraday.vwap_dist_atr = 2.8365 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1603 (in [0.25, 0.6]: fail); 3 times, the last at day 1 14:30
- day 1 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.1274 (>= 0.4: fail); intraday.vwap_dist_atr = 1.1703 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0066 (> 0: fail)
- day 1 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.1312 (>= 0.4: fail); intraday.vwap_dist_atr = 1.4086 (in [-0.3, 0.8]: fail)
- day 1 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.1017 (>= 0.4: fail); intraday.ret_5m = -0.0069 (> 0: fail)
- day 1 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.ret_open_sigma = 0.7584 (>= 0.8: fail); day_type.p_trend_up = 0.0858 (>= 0.4: fail); intraday.vwap_dist_atr = -0.4109 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0035 (> 0: fail)
- day 1 14:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: intraday.ret_open_sigma = 0.7852 (>= 0.8: fail); day_type.p_trend_up = 0.0884 (>= 0.4: fail)
- day 1 14:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 16 — failed: day_type.p_trend_up = 0.0925 (>= 0.4: fail)
- day 1 15:00 — abstention `no_setup` of `power_hour_long` on symbol 16 — failed: intraday.ret_open_sigma = 0.974 (>= 1: fail); intraday.efficiency_30m = 0.0575 (>= 0.4: fail); day_type.p_trend_up = 0.1217 (>= 0.5: fail); intraday.rvol_tod = 0.7715 (>= 1: fail); 3 times, the last at day 1 15:25
- day 1 15:05 — abstention `no_setup` of `power_hour_long` on symbol 16 — failed: intraday.efficiency_30m = 0.0515 (>= 0.4: fail); day_type.p_trend_up = 0.1373 (>= 0.5: fail); intraday.rvol_tod = 0.7674 (>= 1: fail); 2 times, the last at day 1 15:10
- day 1 15:15 — abstention `no_setup` of `power_hour_long` on symbol 16 — failed: day_type.p_trend_up = 0.1432 (>= 0.5: fail); intraday.rvol_tod = 0.7746 (>= 1: fail)
- day 1 15:30 — abstention `no_setup` of `power_hour_long` on symbol 16 — failed: intraday.ret_open_sigma = 0.9025 (>= 1: fail); intraday.efficiency_30m = 0.0909 (>= 0.4: fail); intraday.range_pos = 0.6962 (>= 0.75: fail); day_type.p_trend_up = 0.0949 (>= 0.5: fail); intraday.rvol_tod = 0.7745 (>= 1: fail); 3 times, the last at day 1 15:40

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 1, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = {absent: true}, `evidence.day_type.p_trend_up.note` = >= 0.4: fail, `evidence.day_type.p_trend_up.value` = 0.0925, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 325, `strategy` = vwap_pullback_long, `symbol` = 16 | `code` = no_setup, `day_offset` = 1, `evidence.day_type.p_trend_up.missing` = false, `evidence.day_type.p_trend_up.norm` = –, `evidence.day_type.p_trend_up.note` = >= 0.4: fail, `evidence.day_type.p_trend_up.value` = 0.0925, `evidence.day_type.p_trend_up.weight` = 0, `failed` = [day_type.p_trend_up], `minute` = 325, `strategy` = vwap_pullback_long, `symbol` = 16 | pass | Every other forming and setup condition of vwap_pullback_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of vwap_pullback_long passes; day_type.p_trend_up fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.vwap_pullback_cond_p_trend_up end -->

<!-- case:playbook.vwap_pullback_cond_ret_5m begin -->
### `playbook.vwap_pullback_cond_ret_5m`

**vwap_pullback_long: the setup nearly forms but the 5-minute return fails**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_cond_ret_5m.toml`

**Setup:** A natural session: seed 15, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows vwap_pullback_long on symbol 8 at 14:30.

```bash
artha case run playbook.vwap_pullback_cond_ret_5m    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_cond_ret_5m --dump abstention --symbol 8    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_cond_ret_5m --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — abstention `no_setup` of `orb_long` on symbol 8 — failed: intraday.rvol_tod = 1.2162 (>= 1.5: fail)
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6618 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.0401 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0698 (in [0.25, 0.6]: fail); 6 times, the last at day 0 11:25
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6756 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.1243 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0739 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0005 (> 0: fail); 2 times, the last at day 0 11:10
- day 0 14:00 — abstention `no_setup` of `range_break_long` on symbol 8 — failed: intraday.range_30m_atr = 2.2537 (<= 2: fail); intraday.last_vs_high_30m_atr = -2.083 (>= -0.3: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.vwap_dist_atr = 4.8012 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.154 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0016 (> 0: fail); 3 times, the last at day 0 14:10
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.vwap_dist_atr = 2.0702 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0039 (> 0: fail); 3 times, the last at day 0 14:25
- day 0 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_5m = -0.0029 (> 0: fail); 2 times, the last at day 0 14:40
- day 0 14:35 — plan 4 `vwap_pullback_long` (shadow): entry limit 110.94, stop 110.76, target 112.81, R/share 0.18, P(target) 0.0503 (uncalibrated), E[R net, lo] -1.1436; final status shadow
- day 0 14:35 — abstention `costs_exceed_edge` of `vwap_pullback_long` on symbol 8 — failed: outcome.exp_r_net_lo = -1.1436 (>= -1: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.vwap_dist_atr = 1.0729 (in [-0.3, 0.8]: fail)
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 8 — failed: intraday.range_30m_atr = 2.3763 (<= 2: fail)
- day 0 14:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.7435 (in [-0.3, 0.8]: fail)
- day 0 14:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.4715 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0008 (> 0: fail)
- day 0 15:05 — abstention `no_setup` of `power_hour_long` on symbol 8 — failed: intraday.efficiency_30m = 0.3917 (>= 0.4: fail); 4 times, the last at day 0 15:25
- day 0 15:10 — plan 10 `power_hour_long` (real): entry limit 112.13, stop 111.65, target 112.87, R/share 0.49, P(target) 0.3796 (uncalibrated), E[R net, lo] -0.5368; final status rejected
- day 0 15:10 — sizing of plan 10: qty 0 = the smallest of risk 409, cash 511, position cap 89, liquidity 9968, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:10 — risk decision 9 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:30 — plan 13 `power_hour_long` (real): entry limit 113.29, stop 112.76, target 114.11, R/share 0.54, P(target) 0.2065 (uncalibrated), E[R net, lo] -0.5297; final status rejected
- day 0 15:30 — sizing of plan 13: qty 0 = the smallest of risk 373, cash 506, position cap 88, liquidity 9989, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:30 — risk decision 12 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:35 — plan 15 `power_hour_long` (real): entry limit 113.68, stop 113.14, target 114.51, R/share 0.55, P(target) 0.1541 (uncalibrated), E[R net, lo] -0.4975; final status rejected
- day 0 15:35 — sizing of plan 15: qty 0 = the smallest of risk 373, cash 504, position cap 87, liquidity 9973, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:35 — risk decision 14 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:40 — plan 17 `power_hour_long` (real): entry limit 113.76, stop 113.22, target 114.59, R/share 0.55, P(target) 0.0889 (uncalibrated), E[R net, lo] -0.3462; final status rejected
- day 0 15:40 — sizing of plan 17: qty 0 = the smallest of risk 373, cash 504, position cap 87, liquidity 10054, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:40 — risk decision 15 on a plan subject: rejected by `bucket_closed` (value 1, limit 0), `zero_quantity` (value 0, limit 0)

**Every check of risk decision 9** (rejected, day 0 15:10, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0005 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 112.14 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 49 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 57675.3 | pass |
| 16 | `bucket_envelope` | 9006.9 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000.0325 | pass |
| 19 | `sector_cap` | 3685.08 | 30000.0976 | pass |
| 20 | `gross_exposure` | 12727.68 | 70000.2277 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 74.34 | 2000.0065 | pass |
| 23 | `liquidity_cap` | 0 | 19709 | pass |
| 24 | `spread_wide` | 3.5673 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -35 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_5m.missing` = false, `evidence.intraday.ret_5m.norm` = {absent: true}, `evidence.intraday.ret_5m.note` = > 0: fail, `evidence.intraday.ret_5m.value` = -0.0029, `evidence.intraday.ret_5m.weight` = 0, `failed` = [intraday.ret_5m], `minute` = 300, `strategy` = vwap_pullback_long, `symbol` = 8 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_5m.missing` = false, `evidence.intraday.ret_5m.norm` = –, `evidence.intraday.ret_5m.note` = > 0: fail, `evidence.intraday.ret_5m.value` = -0.0029, `evidence.intraday.ret_5m.weight` = 0, `failed` = [intraday.ret_5m], `minute` = 300, `strategy` = vwap_pullback_long, `symbol` = 8 | pass | Every other forming and setup condition of vwap_pullback_long passes; intraday.ret_5m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of vwap_pullback_long passes; intraday.ret_5m fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.vwap_pullback_cond_ret_5m end -->

<!-- case:playbook.vwap_pullback_cond_ret_open_sigma begin -->
### `playbook.vwap_pullback_cond_ret_open_sigma`

**vwap_pullback_long: the setup nearly forms but the return since the open in sigmas fails**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_cond_ret_open_sigma.toml`

**Setup:** A natural session: seed 36, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows vwap_pullback_long on symbol 19 at 14:45.

```bash
artha case run playbook.vwap_pullback_cond_ret_open_sigma    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_cond_ret_open_sigma --dump abstention --symbol 19    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_cond_ret_open_sigma --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.vwap_dist_atr = 3.8697 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1445 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0006 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.vwap_dist_atr = 2.7456 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.003 (> 0: fail); 2 times, the last at day 0 14:10
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.ret_open_sigma = 0.7444 (>= 0.8: fail); intraday.vwap_dist_atr = 1.0964 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.004 (> 0: fail)
- day 0 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.ret_open_sigma = 0.7609 (>= 0.8: fail); intraday.vwap_dist_atr = 1.1772 (in [-0.3, 0.8]: fail); 2 times, the last at day 0 14:35
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.ret_open_sigma = 0.6459 (>= 0.8: fail); intraday.ret_5m = -0.0022 (> 0: fail); 2 times, the last at day 0 14:50
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 19 — failed: intraday.last_vs_high_30m_atr = -1.1713 (>= -0.3: fail); 2 times, the last at day 0 14:50
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 19 — failed: intraday.ret_open_sigma = 0.6062 (>= 0.8: fail)

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = {absent: true}, `evidence.intraday.ret_open_sigma.note` = >= 0.8: fail, `evidence.intraday.ret_open_sigma.value` = 0.6062, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 315, `strategy` = vwap_pullback_long, `symbol` = 19 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.ret_open_sigma.missing` = false, `evidence.intraday.ret_open_sigma.norm` = –, `evidence.intraday.ret_open_sigma.note` = >= 0.8: fail, `evidence.intraday.ret_open_sigma.value` = 0.6062, `evidence.intraday.ret_open_sigma.weight` = 0, `failed` = [intraday.ret_open_sigma], `minute` = 315, `strategy` = vwap_pullback_long, `symbol` = 19 | pass | Every other forming and setup condition of vwap_pullback_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of vwap_pullback_long passes; intraday.ret_open_sigma fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.vwap_pullback_cond_ret_open_sigma end -->

<!-- case:playbook.vwap_pullback_cond_vwap_dist_atr begin -->
### `playbook.vwap_pullback_cond_vwap_dist_atr`

**vwap_pullback_long: the setup nearly forms but the distance from VWAP in ATRs fails**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_cond_vwap_dist_atr.toml`

**Setup:** A natural session: seed 15, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset with range_revert_long enabled (dev seed, found by a scan over seeds 1-40). The case follows vwap_pullback_long on symbol 1 at 14:10.

```bash
artha case run playbook.vwap_pullback_cond_vwap_dist_atr    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_cond_vwap_dist_atr --dump abstention --symbol 1    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_cond_vwap_dist_atr --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — abstention `no_setup` of `orb_long` on symbol 1 — failed: intraday.rvol_tod = 1.212 (>= 1.5: fail)
- day 0 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.6566 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.191 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:15
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 5.8092 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.ret_open_sigma = 0.7834 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9638 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1489 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0022 (> 0: fail)
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.8418 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0016 (> 0: fail); 6 times, the last at day 0 14:30
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.vwap_dist_atr = 3.9924 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:40
- day 0 14:30 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.4231 (<= 2: fail); intraday.last_vs_high_30m_atr = -1.9334 (>= -0.3: fail); 3 times, the last at day 0 14:40
- day 0 14:45 — abstention `no_setup` of `range_break_long` on symbol 1 — failed: intraday.range_30m_atr = 2.3822 (<= 2: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 1 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.4518 (in [-0.3, 0.8]: fail); 3 times, the last at day 0 14:55
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 1 — failed: intraday.efficiency_30m = 0.3125 (>= 0.4: fail); 4 times, the last at day 0 15:20
- day 0 15:10 — plan 9 `power_hour_long` (real): entry limit 158.96, stop 158.33, target 159.93, R/share 0.64, P(target) 0.3918 (uncalibrated), E[R net, lo] -0.4217; final status rejected
- day 0 15:10 — sizing of plan 9: qty 0 = the smallest of risk 334, cash 361, position cap 62, liquidity 33287, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:10 — risk decision 8 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:25 — plan 11 `power_hour_long` (real): entry limit 159.81, stop 159.16, target 160.81, R/share 0.66, P(target) 0.2666 (uncalibrated), E[R net, lo] -0.4416; final status rejected
- day 0 15:25 — sizing of plan 11: qty 0 = the smallest of risk 326, cash 359, position cap 62, liquidity 33138, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:25 — risk decision 10 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:30 — plan 12 `power_hour_long` (real): entry limit 160.29, stop 159.64, target 161.29, R/share 0.66, P(target) 0.238 (uncalibrated), E[R net, lo] -0.435; final status rejected
- day 0 15:30 — sizing of plan 12: qty 0 = the smallest of risk 326, cash 358, position cap 62, liquidity 33358, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:30 — risk decision 11 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:35 — plan 14 `power_hour_long` (real): entry limit 160.69, stop 160.04, target 161.69, R/share 0.66, P(target) 0.1731 (uncalibrated), E[R net, lo] -0.4695; final status rejected
- day 0 15:35 — sizing of plan 14: qty 0 = the smallest of risk 321, cash 357, position cap 62, liquidity 33237, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:35 — risk decision 13 on a plan subject: rejected by `zero_quantity` (value 0, limit 0)
- day 0 15:40 — plan 16 `power_hour_long` (real): entry limit 160.9, stop 160.26, target 161.88, R/share 0.65, P(target) 0.1091 (uncalibrated), E[R net, lo] -0.3687; final status rejected
- day 0 15:40 — sizing of plan 16: qty 0 = the smallest of risk 325, cash 356, position cap 62, liquidity 33523, bucket 0 (Kelly scale 1); binding bound bucket
- day 0 15:40 — risk decision 16 on a plan subject: rejected by `bucket_closed` (value 1, limit 0), `zero_quantity` (value 0, limit 0)

**Every check of risk decision 8** (rejected, day 0 15:10, a plan subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0005 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 158.97 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 64 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 57675.3 | pass |
| 16 | `bucket_envelope` | 9006.9 | 9090.9091 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000.0325 | pass |
| 19 | `sector_cap` | 3685.08 | 30000.0976 | pass |
| 20 | `gross_exposure` | 12727.68 | 70000.2277 | pass |
| 21 | `max_open_positions` | 3 | 8 | pass |
| 22 | `open_risk` | 74.34 | 2000.0065 | pass |
| 23 | `liquidity_cap` | 0 | 56773 | pass |
| 24 | `spread_wide` | 1.8872 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -35 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| abstention | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_dist_atr.missing` = false, `evidence.intraday.vwap_dist_atr.norm` = {absent: true}, `evidence.intraday.vwap_dist_atr.note` = in [-0.3, 0.8]: fail, `evidence.intraday.vwap_dist_atr.value` = 3.9924, `evidence.intraday.vwap_dist_atr.weight` = 0, `failed` = [intraday.vwap_dist_atr], `minute` = 280, `strategy` = vwap_pullback_long, `symbol` = 1 | `code` = no_setup, `day_offset` = 0, `evidence.intraday.vwap_dist_atr.missing` = false, `evidence.intraday.vwap_dist_atr.norm` = –, `evidence.intraday.vwap_dist_atr.note` = in [-0.3, 0.8]: fail, `evidence.intraday.vwap_dist_atr.value` = 3.9924, `evidence.intraday.vwap_dist_atr.weight` = 0, `failed` = [intraday.vwap_dist_atr], `minute` = 280, `strategy` = vwap_pullback_long, `symbol` = 1 | pass | Every other forming and setup condition of vwap_pullback_long passes; intraday.vwap_dist_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition. |

**Why:** Every other forming and setup condition of vwap_pullback_long passes; intraday.vwap_dist_atr fails its threshold, so the playbook abstains with NoSetup and the evidence names the failing condition.

<!-- case:playbook.vwap_pullback_cond_vwap_dist_atr end -->

<!-- case:playbook.vwap_pullback_expired begin -->
### `playbook.vwap_pullback_expired`

**vwap_pullback_long proposes a plan at a pullback to VWAP that expires unentered**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_expired.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only vwap_pullback_long enabled. Symbol 3 follows a scripted path through 19 waypoints with noise 0.28 (found by a search over dev-seed paths): a stair-step rise with higher lows, then a pullback towards VWAP.

![Scripted path of playbook.vwap_pullback_expired: price against minute of session, fills in red](../assets/cases/playbook.vwap_pullback_expired.svg)

```bash
artha case run playbook.vwap_pullback_expired    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_expired --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_expired --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 10:55
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0.0649 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 2 times, the last at day 0 10:40
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.7766 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0.1818 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0012 (> 0: fail)
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.6911 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.ret_5m = -0.0016 (> 0: fail)
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 0.8173 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:10
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.2378 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0476 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 3 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = 9.266 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0529 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0012 (> 0: fail); 3 times, the last at day 0 14:30
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = 4.7966 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0045 (> 0: fail); 3 times, the last at day 0 14:20
- day 0 14:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_5m = -0.0041 (> 0: fail)
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: day_type.p_trend_up = 0.3962 (>= 0.4: fail); intraday.vwap_dist_atr = -1.7812 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.6608 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0012 (> 0: fail); 2 times, the last at day 0 14:40
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: day_type.p_trend_up = 0.3903 (>= 0.4: fail); intraday.vwap_dist_atr = -1.8362 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.6608 (in [0.25, 0.6]: fail)
- day 0 14:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = -0.3285 (in [-0.3, 0.8]: fail)
- day 0 14:55 — plan 1 `vwap_pullback_long` (real): entry limit 50.97, stop 50.81, target 52.1, R/share 0.16, P(target) 0 (uncalibrated), E[R net, lo] -0.0958; final status expired
- day 0 14:55 — sizing of plan 1: qty 196 = the smallest of risk 1158, cash 1952, position cap 196, liquidity 10453, bucket 266 (Kelly scale 1); binding bound position_cap
- day 0 14:55 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:55 — order 1 (entry) buy limit at 50.97 × 196: new → expired (plan expiry)
- day 0 14:55 — order 2 (stop_loss) sell stop at 50.81 × 196: held → cancelled (parent expired)
- day 0 14:55 — order 3 (take_profit) sell limit at 52.1 × 196: held → cancelled (parent expired)
- day 0 14:55 — ledger `reserve`: reserved 9990.12; balances after: settled 100000, unsettled 0, reserved 9990.12
- day 0 15:05 — ledger `release`: reserved -9990.12; balances after: settled 100000, unsettled 0, reserved 0

**Every check of risk decision 1** (approved, day 0 14:55, a plan subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 50.97 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 196 | 0 | pass |
| 14 | `invalid_stop` | 16 | 3 | pass |
| 15 | `insufficient_cash` | 10040.0706 | 100000 | pass |
| 16 | `bucket_envelope` | 10040.0706 | 13636.3636 | pass |
| 17 | `position_cap` | 9990.12 | 10000 | pass |
| 18 | `symbol_concentration` | 9990.12 | 10000 | pass |
| 19 | `sector_cap` | 9990.12 | 30000 | pass |
| 20 | `gross_exposure` | 9990.12 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 42.3037 | 2000 | pass |
| 23 | `liquidity_cap` | 196 | 49902 | pass |
| 24 | `spread_wide` | 5.8852 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -45 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 50.97, type: limit}, `id` = 1, `minute` = 325, `r_per_share` = 0.16, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 50.81, `strategy` = vwap_pullback_long, `symbol` = 3, `target_px` = 52.1 | `day_offset` = 0, `entry` = {px: 50.97, type: limit}, `id` = 1, `minute` = 325, `r_per_share` = 0.16, `reason` = plan expiry, `status` = expired, `statuses` = [proposed, sized, approved, working, expired], `stop_px` = 50.81, `strategy` = vwap_pullback_long, `symbol` = 3, `target_px` = 52.1 | pass | the vwap_pullback_long plan ends expired |

**Why:** The pullback meets the setup (above VWAP most of the day, higher lows, a 25-60 % pullback near VWAP); the limit entry is not reached within expiry_min = 10 minutes.

<!-- case:playbook.vwap_pullback_expired end -->

<!-- case:playbook.vwap_pullback_session_end begin -->
### `playbook.vwap_pullback_session_end`

**vwap_pullback_long enters late and is closed at flat_by**

**Shows:** [docs/08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon](../08-strategies-and-plans.md#42-vwap_pullback_long--pullback-to-vwap-in-an-up-trend-latemorning-afternoon) · **Level:** run · **Case file:** `cases/playbook/vwap_pullback_session_end.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only vwap_pullback_long enabled. Symbol 3 follows a scripted path through 21 waypoints with noise 0.18 (found by a search over dev-seed paths): a stair-step rise, a late pullback to VWAP and a dip that fills the entry.

![Scripted path of playbook.vwap_pullback_session_end: price against minute of session, fills in red](../assets/cases/playbook.vwap_pullback_session_end.svg)

```bash
artha case run playbook.vwap_pullback_session_end    # the expectations, pass or fail, and the output hash
artha case run playbook.vwap_pullback_session_end --dump plan --symbol 3    # the rows behind them, as JSON lines
artha case run playbook.vwap_pullback_session_end --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.628 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0.0702 (in [0.25, 0.6]: fail)
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:05
- day 0 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.pullback_depth = 0.0976 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0016 (> 0: fail); 2 times, the last at day 0 10:55
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.7919 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.ret_5m = -0.0014 (> 0: fail)
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 0.9794 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:15
- day 0 11:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.1725 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0693 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail); 2 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_5m = -0.0031 (> 0: fail)
- day 0 14:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = -0.442 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0016 (> 0: fail)
- day 0 14:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = -0.9716 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.6 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0014 (> 0: fail)
- day 0 14:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.vwap_dist_atr = -0.5232 (in [-0.3, 0.8]: fail)
- day 0 14:20 — plan 1 `vwap_pullback_long` (real): entry limit 50.85, stop 50.7, target 51.76, R/share 0.15, P(target) 0.002 (uncalibrated), E[R net, lo] 0.0259; final status closed
- day 0 14:20 — sizing of plan 1: qty 196 = the smallest of risk 1214, cash 1956, position cap 196, liquidity 10604, bucket 266 (Kelly scale 1); binding bound position_cap
- day 0 14:20 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 14:20 — order 1 (entry) buy limit at 50.85 × 196: new → filled
- day 0 14:20 — order 2 (stop_loss) sell stop at 50.7 × 196: held → new → cancelled (exit: SessionEnd)
- day 0 14:20 — order 3 (take_profit) sell limit at 51.76 × 196: held → new → cancelled (exit: SessionEnd)
- day 0 14:20 — ledger `reserve`: reserved 9966.6; balances after: settled 100000, unsettled 0, reserved 9966.6
- day 0 14:21 — fill of order 1 (entry): buy × 196 at 50.85 (reference 50.845, slippage 0.9834 bp, fees 0); its bar 14:20–14:21: open 50.85, high 50.85, low 50.84, close 50.85, volume 10530
- day 0 14:21 — ledger `release`: reserved -9966.6; balances after: settled 100000, unsettled 0, reserved 0
- day 0 14:21 — ledger `buy`: settled -9966.6; balances after: settled 90033.4, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 4 (exit) sell market × 196: new → filled
- day 0 15:51 — fill of order 4 (exit): sell × 196 at 50.9 (reference 50.905, slippage 0.9822 bp, fees 0.3099); its bar 15:50–15:51: open 50.9, high 50.91, low 50.9, close 50.9, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 9976.0901, settles on 2025-01-03; balances after: settled 90033.4, unsettled 9976.0901, reserved 0
- day 0 15:51 — trade closed by session_end: 196 shares, entry 50.85, exit 50.9, net 9.4901, R 0.3228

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
| 10 | `price_below_min` | 50.85 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 196 | 0 | pass |
| 14 | `invalid_stop` | 15 | 3 | pass |
| 15 | `insufficient_cash` | 10016.433 | 100000 | pass |
| 16 | `bucket_envelope` | 10016.433 | 13636.3636 | pass |
| 17 | `position_cap` | 9966.6 | 10000 | pass |
| 18 | `symbol_concentration` | 9966.6 | 10000 | pass |
| 19 | `sector_cap` | 9966.6 | 30000 | pass |
| 20 | `gross_exposure` | 9966.6 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 40.3588 | 2000 | pass |
| 23 | `liquidity_cap` | 196 | 49902 | pass |
| 24 | `spread_wide` | 5.9003 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -80 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| plan | `day_offset` = 0, `entry` = {px: 50.85, type: limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.15, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 50.7, `strategy` = vwap_pullback_long, `symbol` = 3, `target_px` = 51.76 | `day_offset` = 0, `entry` = {px: 50.85, type: limit}, `id` = 1, `minute` = 290, `r_per_share` = 0.15, `status` = closed, `statuses` = [proposed, sized, approved, working, open, closed], `stop_px` = 50.7, `strategy` = vwap_pullback_long, `symbol` = 3, `target_px` = 51.76 | pass | the vwap_pullback_long plan is entered and closed |
| trade | `day_offset` = 0, `entry_minute` = 291, `entry_px` = 50.85, `exit` = session_end, `exit_px` = 50.9, `minute` = 381, `qty` = 196, `r` = 0.3228, `strategy` = vwap_pullback_long, `symbol` = 3 | `day_offset` = 0, `entry_minute` = 291, `entry_px` = 50.85, `exit` = session_end, `exit_px` = 50.9, `minute` = 381, `qty` = 196, `r` = 0.3228, `strategy` = vwap_pullback_long, `symbol` = 3 | pass | the trade exits by session_end |

**Why:** The entry fills in the afternoon; the time stop (150 minutes, capped at flat_by) is flat_by, so the position closes at the session end.

<!-- case:playbook.vwap_pullback_session_end end -->

