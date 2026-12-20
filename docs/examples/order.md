# Cases: the order life cycle

An approved plan becomes three orders at once ([10 §2](../10-paper-execution.md#2-order-life-cycle)): the entry, and a stop and a target that share an OCO group and are **held** until the entry fills. When the entry fills, the stop and target become **new** for the filled quantity. When one fills completely, the other is cancelled (reason `oco`). An entry not filled by the plan's expiry is **expired**, and its held children are cancelled with it.

Exits that are not the bracket's own orders are market orders sent by the kernel ([08 §5](../08-strategies-and-plans.md#5-position-management)): the time stop, flat by (15:50), invalidation, the kill switch and manual exits. Each passes the risk gate as an exit, which checks only that it reduces the position. Orders that fail validation at submit (quantity, tick alignment, stop-limit order, sell quantity) are rejected with a reason.

`order.bucket_end_unused` records a reading: `ExitReason::BucketEnd` exists, but Phase 1 never exits at a bucket boundary. A position keeps its bucket's envelope until it closes ([08 §2](../08-strategies-and-plans.md#2-time-buckets) rule 2).

**Try it yourself:** `order.time_stop` with `strategies.orb_long.time_stop_min = 30`. The orb_long position on symbol 1 is closed by the time stop earlier, at 124.53 for −0.34 R instead of 125.11 for +0.51 R. The other two trades of the session do not change.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:order.bracket begin -->
### `order.bracket`

**A plan's bracket: the entry, then a held stop and target that become working when it fills; the target fills and the stop is cancelled**

**Shows:** [docs/10-paper-execution.md#2-order-life-cycle](../10-paper-execution.md#2-order-life-cycle) · **Level:** run · **Case file:** `cases/order/bracket.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.39 (found by a search over dev-seed paths): a morning rise, a tight afternoon range and a break upward (the path of playbook.range_break_target).

![Scripted path of order.bracket: price against minute of session, fills in red](../assets/cases/order.bracket.svg)

```bash
artha case run order.bracket    # the expectations, pass or fail, and the output hash
artha case run order.bracket --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run order.bracket --keep    # store the run so the console can open it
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
| order | `filled_qty` = 195, `id` = 1, `order_kind` = stop_limit, `qty` = 195, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | `filled_qty` = 195, `id` = 1, `order_kind` = stop_limit, `qty` = 195, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | pass | the entry order goes new -> filled |
| order | `filled_qty` = 195, `id` = 3, `oco` = 1, `parent` = 1, `px` = 51.4, `role` = take_profit, `statuses` = [held, new, filled], `symbol` = 3 | `filled_qty` = 195, `id` = 3, `oco` = 1, `parent` = 1, `px` = 51.4, `role` = take_profit, `statuses` = [held, new, filled], `symbol` = 3 | pass | the target is a child: held until the entry fills, then new, then filled |
| order | `filled_qty` = 0, `id` = 2, `oco` = 1, `parent` = 1, `px` = 51.13, `reason` = oco, `role` = stop_loss, `statuses` = [held, new, cancelled], `symbol` = 3 | `filled_qty` = 0, `id` = 2, `oco` = 1, `parent` = 1, `px` = 51.13, `reason` = oco, `role` = stop_loss, `statuses` = [held, new, cancelled], `symbol` = 3 | pass | the stop is the target's OCO sibling: held, new, then cancelled when the target fills |

**Why:** An approved plan produces three intents at once. The stop and target share an OCO group and are held until the entry fills; they then work for the filled quantity. When the target fills completely the stop is cancelled with reason oco.

<!-- case:order.bracket end -->

<!-- case:order.bucket_end_unused begin -->
### `order.bucket_end_unused`

**A position held across a bucket boundary is not exited there: ExitReason::BucketEnd is unused in Phase 1**

**Shows:** [docs/08-strategies-and-plans.md#2-time-buckets](../08-strategies-and-plans.md#2-time-buckets) · **Level:** run · **Case file:** `cases/order/bucket_end_unused.toml`

**Setup:** As fill.market: 100 shares of symbol 3 bought at 10:00 in the open bucket, held all day.

![Scripted path of order.bucket_end_unused: price against minute of session, fills in red](../assets/cases/order.bucket_end_unused.svg)

```bash
artha case run order.bucket_end_unused    # the expectations, pass or fail, and the output hash
artha case run order.bucket_end_unused --dump trade --symbol 3    # the rows behind them, as JSON lines
artha case run order.bucket_end_unused --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50.03 (reference 50, slippage 6 bp, fees 0); its bar 10:00–10:01: open 50.01, high 50.05, low 50.01, close 50.05, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5003; balances after: settled 94997, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 100 at 53 (reference 53, slippage 0 bp, fees 0.1639); its bar 15:50–15:51: open 53, high 53, low 53, close 53, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 5299.8361, settles on 2025-01-03; balances after: settled 94997, unsettled 5299.8361, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50.03, exit 53, net 296.8361, R 2.8819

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
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| trade | `bucket` = open, `entry_minute` = 31, `exit` = session_end, `minute` = 381, `symbol` = 3 | `bucket` = open, `entry_minute` = 31, `exit` = session_end, `minute` = 381, `symbol` = 3 | pass | the trade opened in the open bucket is held through every later bucket and closes at session end |
| trade | `exit` = bucket_end, rows: 0 | no trade row with exit="bucket_end" (1 trade rows in the run), rows: 0 | pass | no trade closes with exit reason bucket_end |
| bucket | rows: {min: 6} | rows: 8 | pass | the buckets change through the day (pre-market, open, morning, midday, observation, afternoon, close) |

**Why:** A position belongs to the bucket in which its plan was created and keeps that bucket's envelope until it is closed, even when held into a later bucket (docs/08 §2 rule 2), so no exit happens at a bucket boundary. BucketEnd exists in the frozen ExitReason enum but no Phase 1 rule produces it (docs/02 §5).

<!-- case:order.bucket_end_unused end -->

<!-- case:order.cancel begin -->
### `order.cancel`

**A working order is cancelled by command**

**Shows:** [docs/10-paper-execution.md#2-order-life-cycle](../10-paper-execution.md#2-order-life-cycle) · **Level:** run · **Case file:** `cases/order/cancel.toml`

**Setup:** Symbol 3 is flat at $50.00. A limit buy of 100 shares at $49.50 (stop $49.00) rests from 10:00; a cancel_order command for order 1 is sent at 10:30.

![Scripted path of order.cancel: price against minute of session, fills in red](../assets/cases/order.cancel.svg)

```bash
artha case run order.cancel    # the expectations, pass or fail, and the output hash
artha case run order.cancel --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run order.cancel --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 49.5 × 100: new → cancelled (cancelled by command)
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → cancelled (parent cancelled)
- day 0 10:00 — ledger `reserve`: reserved 4950; balances after: settled 100000, unsettled 0, reserved 4950
- day 0 10:30 — ledger `release`: reserved -4950; balances after: settled 100000, unsettled 0, reserved 0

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
| 10 | `price_below_min` | 49.5 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 50 | 3 | pass |
| 15 | `insufficient_cash` | 4974.75 | 100000 | pass |
| 16 | `bucket_envelope` | 4974.75 | 22727.2727 | pass |
| 17 | `position_cap` | 4950 | 10000 | pass |
| 18 | `symbol_concentration` | 4950 | 10000 | pass |
| 19 | `sector_cap` | 4950 | 30000 | pass |
| 20 | `gross_exposure` | 4950 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 50 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| order | `filled_qty` = 0, `id` = 1, `reason` = cancelled by command, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `filled_qty` = 0, `id` = 1, `reason` = cancelled by command, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the resting limit is cancelled by the command at 10:30 |
| order | `reason` = parent cancelled, `role` = stop_loss, `statuses` = [held, cancelled], `symbol` = 3 | `reason` = parent cancelled, `role` = stop_loss, `statuses` = [held, cancelled], `symbol` = 3 | pass | its held stop is cancelled with it |

**Why:** Cancel applies to New and PartiallyFilled orders; the held child is cancelled with its parent.

<!-- case:order.cancel end -->

<!-- case:order.expiry begin -->
### `order.expiry`

**An entry not filled by the plan's expiry is expired, and its held children are cancelled**

**Shows:** [docs/10-paper-execution.md#2-order-life-cycle](../10-paper-execution.md#2-order-life-cycle) · **Level:** run · **Case file:** `cases/order/expiry.toml`

**Setup:** Seed 7, a 12-symbol universe, one session, the exercise preset, only range_break_long enabled. Symbol 3 follows a scripted path through 5 waypoints with noise 0.46 (found by a search over dev-seed paths): the path of playbook.range_break_expired.

![Scripted path of order.expiry: price against minute of session, fills in red](../assets/cases/order.expiry.svg)

```bash
artha case run order.expiry    # the expectations, pass or fail, and the output hash
artha case run order.expiry --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run order.expiry --keep    # store the run so the console can open it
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
| order | `filled_qty` = 0, `order_kind` = stop_limit, `px` = {absent: true}, `reason` = plan expiry, `role` = entry, `statuses` = [new, expired], `symbol` = 3 | `filled_qty` = 0, `order_kind` = stop_limit, `px` = –, `reason` = plan expiry, `role` = entry, `statuses` = [new, expired], `symbol` = 3 | pass | the entry is expired at the plan's expiry |
| order | `reason` = parent expired, `role` = stop_loss, `statuses` = [held, cancelled], `symbol` = 3 | `reason` = parent expired, `role` = stop_loss, `statuses` = [held, cancelled], `symbol` = 3 | pass | its held stop is cancelled with the parent |
| order | `reason` = parent expired, `role` = take_profit, `statuses` = [held, cancelled], `symbol` = 3 | `reason` = parent expired, `role` = take_profit, `statuses` = [held, cancelled], `symbol` = 3 | pass | its held target is cancelled with the parent |

**Why:** A plan's entry carries the plan's expiry. Not filled by then, it is expired; its children were never working and are cancelled.

<!-- case:order.expiry end -->

<!-- case:order.flat_by begin -->
### `order.flat_by`

**A position still open at flat_by is closed at market and unfilled entries are cancelled**

**Shows:** [docs/08-strategies-and-plans.md#5-position-management](../08-strategies-and-plans.md#5-position-management) · **Level:** run · **Case file:** `cases/order/flat_by.toml`

**Setup:** Symbol 3 rises from $50.00 at 10:00 to $53.00 at 11:00. 100 shares are bought at 10:00 (stop $49.00); a limit buy of 50 at $40.00 is placed at 14:30 and never fills.

![Scripted path of order.flat_by: price against minute of session, fills in red](../assets/cases/order.flat_by.svg)

```bash
artha case run order.flat_by    # the expectations, pass or fail, and the output hash
artha case run order.flat_by --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run order.flat_by --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50.03 (reference 50, slippage 6 bp, fees 0); its bar 10:00–10:01: open 50.01, high 50.05, low 50.01, close 50.05, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5003; balances after: settled 94997, unsettled 0, reserved 0
- day 0 14:30 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 0 14:30 — order 3 (entry) buy limit at 40 × 50: new → cancelled (flat by)
- day 0 14:30 — order 4 (stop_loss) sell stop at 39 × 50: held → cancelled (parent cancelled)
- day 0 14:30 — ledger `reserve`: reserved 2000; balances after: settled 94997, unsettled 0, reserved 2000
- day 0 15:50 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 5 (exit) sell market × 100: new → filled
- day 0 15:50 — ledger `release`: reserved -2000; balances after: settled 94997, unsettled 0, reserved 0
- day 0 15:51 — fill of order 5 (exit): sell × 100 at 53 (reference 53, slippage 0 bp, fees 0.1639); its bar 15:50–15:51: open 53, high 53, low 53, close 53, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 5299.8361, settles on 2025-01-03; balances after: settled 94997, unsettled 5299.8361, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50.03, exit 53, net 296.8361, R 2.8819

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
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| order | `minute` = 380, `order_kind` = market, `qty` = 100, `role` = exit, `statuses` = [new, filled], `symbol` = 3 | `minute` = 380, `order_kind` = market, `qty` = 100, `role` = exit, `statuses` = [new, filled], `symbol` = 3 | pass | a market exit order is created at 15:50 |
| trade | `exit` = session_end, `exit_px` = 53, `minute` = 381, `qty` = 100, `symbol` = 3 | `exit` = session_end, `exit_px` = 53, `minute` = 381, `qty` = 100, `symbol` = 3 | pass | the trade closes with exit reason session_end |
| order | `order_kind` = limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `order_kind` = limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the second, unfilled entry is cancelled with reason flat by |

**Why:** flat_by is 15:50: working entries are cancelled and every open position is sold at market.

<!-- case:order.flat_by end -->

<!-- case:order.kill begin -->
### `order.kill`

**Engaging the kill switch flattens open positions with exit reason kill**

**Shows:** [docs/09-portfolio-and-risk.md#kill-switch-and-loss-limits](../09-portfolio-and-risk.md#kill-switch-and-loss-limits) · **Level:** run · **Case file:** `cases/order/kill.toml`

**Setup:** Symbol 3 rises from $50.00 at 10:00 to $53.00 at 11:00. 100 shares are bought at 10:00; the kill switch is engaged by command at 11:30.

![Scripted path of order.kill: price against minute of session, fills in red](../assets/cases/order.kill.svg)

```bash
artha case run order.kill    # the expectations, pass or fail, and the output hash
artha case run order.kill --dump trade --symbol 3    # the rows behind them, as JSON lines
artha case run order.kill --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: Kill)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50.03 (reference 50, slippage 6 bp, fees 0); its bar 10:00–10:01: open 50.01, high 50.05, low 50.01, close 50.05, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5003; balances after: settled 94997, unsettled 0, reserved 0
- day 0 11:30 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 11:30 — order 3 (exit) sell market × 100: new → filled
- day 0 11:31 — fill of order 3 (exit): sell × 100 at 53 (reference 53, slippage 0 bp, fees 0.1639); its bar 11:30–11:31: open 53, high 53, low 53, close 53, volume 8238
- day 0 11:31 — ledger `sell`: unsettled 5299.8361, settles on 2025-01-03; balances after: settled 94997, unsettled 5299.8361, reserved 0
- day 0 11:31 — trade closed by kill: 100 shares, entry 50.03, exit 53, net 296.8361, R 2.8819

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
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| trade | `entry_minute` = 31, `exit` = kill, `exit_px` = 53, `minute` = 121, `qty` = 100, `symbol` = 3 | `entry_minute` = 31, `exit` = kill, `exit_px` = 53, `minute` = 121, `qty` = 100, `symbol` = 3 | pass | the position is sold at market with exit reason kill |
| kill | `minute` = 120, `reason` = case | `minute` = 120, `reason` = case | pass | the kill switch is engaged by the command |

**Why:** Engaging the kill switch cancels working entries and sends a market exit for every position; the trades close with exit reason kill.

<!-- case:order.kill end -->

<!-- case:order.rejected_at_submit begin -->
### `order.rejected_at_submit`

**Orders that fail validation at submit are rejected with a reason**

**Shows:** [docs/10-paper-execution.md#2-order-life-cycle](../10-paper-execution.md#2-order-life-cycle) · **Level:** run · **Case file:** `cases/order/rejected_at_submit.toml`

**Setup:** Symbol 3 is flat at $50.00. Three manual buys of 100 shares: at 10:00 a limit at $49.555, at 10:10 a stop-limit with trigger $50.60 and limit $50.50, at 10:20 a buy stop at $50.50.

![Scripted path of order.rejected_at_submit: price against minute of session, fills in red](../assets/cases/order.rejected_at_submit.svg)

```bash
artha case run order.rejected_at_submit    # the expectations, pass or fail, and the output hash
artha case run order.rejected_at_submit --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run order.rejected_at_submit --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 49.555 × 100: rejected (price 49.555 not positive and tick-aligned)
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: cancelled (parent rejected)
- day 0 10:00 — ledger `reserve`: reserved 4956; balances after: settled 100000, unsettled 0, reserved 4956
- day 0 10:00 — ledger `release`: reserved -4956; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:10 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 0 10:10 — order 3 (entry) buy stop_limit (stop 50.6, limit 50.5) × 100: rejected (stop-limit trigger above its limit)
- day 0 10:10 — order 4 (stop_loss) sell stop at 49 × 100: cancelled (parent rejected)
- day 0 10:10 — ledger `reserve`: reserved 5050; balances after: settled 100000, unsettled 0, reserved 5050
- day 0 10:10 — ledger `release`: reserved -5050; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:20 — risk decision 3 on a manual subject: approved, all 27 checks passed
- day 0 10:20 — order 5 (entry) buy stop at 50.5 × 100: rejected (buy stop not supported in Phase 1)
- day 0 10:20 — order 6 (stop_loss) sell stop at 49 × 100: cancelled (parent rejected)
- day 0 10:20 — ledger `reserve`: reserved 5075.25; balances after: settled 100000, unsettled 0, reserved 5075.25
- day 0 10:20 — ledger `release`: reserved -5075.25; balances after: settled 100000, unsettled 0, reserved 0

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
| 10 | `price_below_min` | 49.555 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 56 | 3 | pass |
| 15 | `insufficient_cash` | 4980.78 | 100000 | pass |
| 16 | `bucket_envelope` | 4980.78 | 22727.2727 | pass |
| 17 | `position_cap` | 4955.5 | 10000 | pass |
| 18 | `symbol_concentration` | 4955.5 | 10000 | pass |
| 19 | `sector_cap` | 4955.5 | 30000 | pass |
| 20 | `gross_exposure` | 4955.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 55.5 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| order | `minute` = 30, `order_kind` = limit, `reason` = price 49.555 not positive and tick-aligned, `role` = entry, `statuses` = [rejected], `symbol` = 3 | `minute` = 30, `order_kind` = limit, `reason` = price 49.555 not positive and tick-aligned, `role` = entry, `statuses` = [rejected], `symbol` = 3 | pass | a limit price off the tick is rejected |
| order | `minute` = 40, `order_kind` = stop_limit, `reason` = stop-limit trigger above its limit, `role` = entry, `statuses` = [rejected], `symbol` = 3 | `minute` = 40, `order_kind` = stop_limit, `reason` = stop-limit trigger above its limit, `role` = entry, `statuses` = [rejected], `symbol` = 3 | pass | a stop-limit buy whose trigger is above its limit is rejected |
| order | `minute` = 50, `order_kind` = stop, `reason` = buy stop not supported in Phase 1, `role` = entry, `statuses` = [rejected], `symbol` = 3 | `minute` = 50, `order_kind` = stop, `reason` = buy stop not supported in Phase 1, `role` = entry, `statuses` = [rejected], `symbol` = 3 | pass | a buy stop is not supported in Phase 1 and is rejected |

**Why:** The broker validates every intent at submit (docs/10 §2): positive quantity, positive tick-aligned prices, a buy stop-limit's trigger at or below its limit, and only the order kinds Phase 1 supports. A failure is Rejected with the reason.

<!-- case:order.rejected_at_submit end -->

<!-- case:order.time_stop begin -->
### `order.time_stop`

**The time stop sends a market exit order**

**Shows:** [docs/08-strategies-and-plans.md#5-position-management](../08-strategies-and-plans.md#5-position-management) · **Level:** run · **Case file:** `cases/order/time_stop.toml`

**Setup:** A natural session: seed 36, a 20-symbol universe, 1 session(s), burn-in 0, the exercise preset and the default playbooks (dev seed, found by a search over seeds 1-40). The case follows symbol 1 (the orb_long trade of playbook.orb_time_stop).

```bash
artha case run order.time_stop    # the expectations, pass or fail, and the output hash
artha case run order.time_stop --dump order --symbol 1    # the rows behind them, as JSON lines
artha case run order.time_stop --keep    # store the run so the console can open it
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
| order | `minute` = 135, `order_kind` = market, `qty` = 80, `role` = exit, `statuses` = [new, filled], `symbol` = 1 | `minute` = 135, `order_kind` = market, `qty` = 80, `role` = exit, `statuses` = [new, filled], `symbol` = 1 | pass | a market exit order is created at the plan's time stop |
| trade | `entry_minute` = 16, `exit` = time_stop, `exit_px` = 125.11, `minute` = 136, `r` = 0.5093, `symbol` = 1 | `entry_minute` = 16, `exit` = time_stop, `exit_px` = 125.11, `minute` = 136, `r` = 0.5093, `symbol` = 1 | pass | the trade closes with exit reason time_stop |
| order | `reason` = exit: TimeStop, `role` = stop_loss, `statuses` = [held, new, cancelled], `symbol` = 1 | `reason` = exit: TimeStop, `role` = stop_loss, `statuses` = [held, new, cancelled], `symbol` = 1 | pass | the bracket's stop is cancelled when the position is exited |

**Why:** At time_stop the kernel cancels the bracket's working children and sends a market sell for the position.

<!-- case:order.time_stop end -->

