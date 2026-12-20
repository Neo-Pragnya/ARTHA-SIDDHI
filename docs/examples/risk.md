# Cases: the risk gate

Every order intent passes the risk gate before it reaches the broker ([09 §5](../09-portfolio-and-risk.md#5-risk-gate)). The gate runs **all 27 checks every time**, with no short circuit, so a decision always shows the whole picture: each check's value against its limit, in the check's own unit (fractions of equity for the loss checks, dollars for cash and exposure checks, shares for quantity checks, seconds for staleness, a count for positions). It approves only when every check passes.

There is one case per check (`RiskCode`). Nearly every case has a **control run**: the same order with the one limit relaxed, or sent at a moment when the limit is not breached, and approved. Read the two decision rows of the expectation table together. The table after *What happens* lists all 27 checks of the main run's rejected decision, and of its first approved decision when it has one. `--dump decision --control` prints the control run's decisions with every check.

Plans, manual orders and exits are checked differently. A plan or a manual order gets every check, and a manual buy without a stop fails `invalid_stop`. An exit gets only `environment_refused`, `halted` (a halted exit is queued, not refused), `duplicate_intent` and the check that it reduces the position. Exits are never blocked by loss limits or the kill switch.

Two checks are unit cases, because a run cannot reach them from configuration: `environment_refused` (a live environment is refused before any run exists) and `duplicate_intent` (a second intent with an approved idempotency key).

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:risk.bucket_closed begin -->
### `risk.bucket_closed`

**An entry in a bucket that takes no entries is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/bucket_closed.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy is sent at 13:40, in the observation bucket (13:30-14:00, entries = false).

![Scripted path of risk.bucket_closed: price against minute of session, fills in red](../assets/cases/risk.bucket_closed.svg)

```bash
artha case run risk.bucket_closed    # the expectations, pass or fail, and the output hash
artha case run risk.bucket_closed --dump decision    # the rows behind them, as JSON lines
artha case run risk.bucket_closed --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 13:40 — risk decision 1 on a manual subject: rejected by `bucket_closed` (value 1, limit 0), `bucket_envelope` (value 5026.005, limit 0)

**Every check of risk decision 1** (rejected, day 0 13:40, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 1 | 0 | **fail** |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 50.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 0 | **fail** |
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
| 27 | `overnight_not_allowed` | -130 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.bucket_closed.limit` = 0, `check.bucket_closed.value` = 1, `failed` = [bucket_closed, bucket_envelope], `minute` = 250, `subject_kind` = manual | `approved` = false, `check.bucket_closed.limit` = 0, `check.bucket_closed.value` = 1, `failed` = [bucket_closed, bucket_envelope], `minute` = 250, `subject_kind` = manual | pass | BucketClosed fails unless the entry's bucket is the current one, enabled, takes entries and is before its entry cut-off |
| decision (control) | `approved` = true, `minute` = 200, `subject_kind` = manual | `approved` = true, `minute` = 200, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** BucketClosed fails unless the entry's bucket is the current one, enabled, takes entries and is before its entry cut-off; at 12:50 (midday) the same order passes. The observation bucket's weight is 0, so its envelope ($0) fails too.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 200}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.bucket_closed --dump <kind> --control` prints its rows.

<!-- case:risk.bucket_closed end -->

<!-- case:risk.bucket_envelope begin -->
### `risk.bucket_envelope`

**An entry that would overfill its bucket's envelope is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/bucket_envelope.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 500 shares is sent at 10:00, in the open bucket (weight 25/110 of equity). The exposure caps are raised so that only the envelope binds.

![Scripted path of risk.bucket_envelope: price against minute of session, fills in red](../assets/cases/risk.bucket_envelope.svg)

```bash
artha case run risk.bucket_envelope    # the expectations, pass or fail, and the output hash
artha case run risk.bucket_envelope --dump decision    # the rows behind them, as JSON lines
artha case run risk.bucket_envelope --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `bucket_envelope` (value 25130.025, limit 22727.2727)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 500 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 25130.025 | 100000 | pass |
| 16 | `bucket_envelope` | 25130.025 | 22727.2727 | **fail** |
| 17 | `position_cap` | 25005 | 100000 | pass |
| 18 | `symbol_concentration` | 25005 | 100000 | pass |
| 19 | `sector_cap` | 25005 | 100000 | pass |
| 20 | `gross_exposure` | 25005 | 100000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 505 | 2000 | pass |
| 23 | `liquidity_cap` | 500 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.bucket_envelope.limit` = 22727.2727, `check.bucket_envelope.value` = 25130.025, `failed` = [bucket_envelope], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.bucket_envelope.limit` = 22727.2727, `check.bucket_envelope.value` = 25130.025, `failed` = [bucket_envelope], `minute` = 30, `subject_kind` = manual | pass | BucketEnvelope passes while the bucket's used and reserved cash plus this order's need stays within the envelope (weight x equity). |
| decision (control) | `approved` = true, `check.bucket_envelope.limit` = 100000, `check.bucket_envelope.value` = 25130.025, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.bucket_envelope.limit` = 100000, `check.bucket_envelope.value` = 25130.025, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** BucketEnvelope passes while the bucket's used and reserved cash plus this order's need stays within the envelope (weight x equity). Need = 500 x 50.26005 = $25,130.025 against 25/110 x $100,000 = $22,727.27; the control gives the open bucket the whole of equity (weight 110/110).

**Try changing:** the control run is this case with `policy.buckets.open.weight_num` = 110 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.bucket_envelope --dump <kind> --control` prints its rows.

<!-- case:risk.bucket_envelope end -->

<!-- case:risk.daily_loss_limit begin -->
### `risk.daily_loss_limit`

**After the day's loss passes max_daily_loss, a new entry is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/daily_loss_limit.toml`

**Setup:** Symbol 3 is flat at $50.00 for an hour, then falls to $47.00 by 11:00. A buy of 100 shares at 10:00 (stop $49.00) is stopped out on the way down; a second buy of 100 shares (stop $46.00) is sent at 12:00. max_daily_loss is 0.0005 (0.05 %).

![Scripted path of risk.daily_loss_limit: price against minute of session, fills in red](../assets/cases/risk.daily_loss_limit.svg)

```bash
artha case run risk.daily_loss_limit    # the expectations, pass or fail, and the output hash
artha case run risk.daily_loss_limit --dump decision    # the rows behind them, as JSON lines
artha case run risk.daily_loss_limit --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → filled
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:40 — fill of order 2 (stop_loss): sell × 100 at 49 (reference 49, slippage 0 bp, fees 0.1528); its bar 10:39–10:40: open 49.08, high 49.08, low 49, close 49, volume 11427
- day 0 10:40 — ledger `sell`: unsettled 4899.8472, settles on 2025-01-03; balances after: settled 95000, unsettled 4899.8472, reserved 0
- day 0 10:40 — trade closed by stop: 100 shares, entry 50, exit 49, net -100.1528, R -1.0015
- day 0 12:00 — risk decision 2 on a manual subject: rejected by `daily_loss_limit` (value 0.001, limit 0.0005)

**Every check of risk decision 2** (rejected, day 0 12:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0.001 | 0.0005 | **fail** |
| 4 | `drawdown_limit` | 0.001 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 47.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 4724.505 | 95000 | pass |
| 16 | `bucket_envelope` | 4724.505 | 9090.9091 | pass |
| 17 | `position_cap` | 4701 | 10000 | pass |
| 18 | `symbol_concentration` | 4701 | 9989.9847 | pass |
| 19 | `sector_cap` | 4701 | 29969.9542 | pass |
| 20 | `gross_exposure` | 4701 | 69929.893 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 101 | 1997.9969 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4.2553 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -230 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.0005 | pass |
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
| decision | `approved` = false, `check.daily_loss_limit.limit` = 0.0005, `check.daily_loss_limit.value` = 0.001, `failed` = [daily_loss_limit], `minute` = 150, `subject_kind` = manual | `approved` = false, `check.daily_loss_limit.limit` = 0.0005, `check.daily_loss_limit.value` = 0.001, `failed` = [daily_loss_limit], `minute` = 150, `subject_kind` = manual | pass | DailyLossLimit states the day's loss as a fraction of start-of-day equity and passes while it is at most max_daily_loss |
| decision (control) | `approved` = true, `check.daily_loss_limit.limit` = 0.015, `check.daily_loss_limit.value` = 0.001, `minute` = 150, `subject_kind` = manual | `approved` = true, `check.daily_loss_limit.limit` = 0.015, `check.daily_loss_limit.value` = 0.001, `minute` = 150, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** DailyLossLimit states the day's loss as a fraction of start-of-day equity and passes while it is at most max_daily_loss; the stop-out lost about 0.1 %, more than 0.05 %. With the default 1.5 % the second order passes. The stop-out lost $100.15 (100 shares from $50.01 to $49.00 plus fees) of $100,000, 0.0010015 of start-of-day equity, above 0.0005.

**Try changing:** the control run is this case with `policy.max_daily_loss` = 0.015 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.daily_loss_limit --dump <kind> --control` prints its rows.

<!-- case:risk.daily_loss_limit end -->

<!-- case:risk.drawdown_limit begin -->
### `risk.drawdown_limit`

**After the drawdown from peak equity passes max_drawdown, a new entry is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/drawdown_limit.toml`

**Setup:** As in risk.daily_loss_limit, but the limit lowered is max_drawdown (0.05 %) and max_daily_loss keeps its default.

![Scripted path of risk.drawdown_limit: price against minute of session, fills in red](../assets/cases/risk.drawdown_limit.svg)

```bash
artha case run risk.drawdown_limit    # the expectations, pass or fail, and the output hash
artha case run risk.drawdown_limit --dump decision    # the rows behind them, as JSON lines
artha case run risk.drawdown_limit --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: Kill)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:36 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 10:36 — order 3 (exit) sell market × 100: new → filled
- day 0 10:37 — fill of order 3 (exit): sell × 100 at 49.35 (reference 49.4, slippage 10.1215 bp, fees 0.1538); its bar 10:36–10:37: open 49.37, high 49.37, low 49.3, close 49.3, volume 3257
- day 0 10:37 — ledger `sell`: unsettled 4934.8462, settles on 2025-01-03; balances after: settled 95000, unsettled 4934.8462, reserved 0
- day 0 10:37 — trade closed by kill: 100 shares, entry 50, exit 49.35, net -65.1538, R -0.6515
- day 0 12:00 — risk decision 3 on a manual subject: rejected by `kill_switch` (value 1, limit 0), `drawdown_limit` (value 0.0007, limit 0.0005)

**Every check of risk decision 3** (rejected, day 0 12:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 1 | 0 | **fail** |
| 3 | `daily_loss_limit` | 0.0007 | 0.015 | pass |
| 4 | `drawdown_limit` | 0.0007 | 0.0005 | **fail** |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 47.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 4724.505 | 95000 | pass |
| 16 | `bucket_envelope` | 4724.505 | 9090.9091 | pass |
| 17 | `position_cap` | 4701 | 10000 | pass |
| 18 | `symbol_concentration` | 4701 | 9993.4846 | pass |
| 19 | `sector_cap` | 4701 | 29980.4539 | pass |
| 20 | `gross_exposure` | 4701 | 69954.3923 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 101 | 1998.6969 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4.2553 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -230 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.0005 | pass |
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
| decision | `approved` = false, `check.drawdown_limit.limit` = 0.0005, `check.drawdown_limit.value` = 0.0007, `failed` = [kill_switch, drawdown_limit], `minute` = 150, `subject_kind` = manual | `approved` = false, `check.drawdown_limit.limit` = 0.0005, `check.drawdown_limit.value` = 0.0007, `failed` = [kill_switch, drawdown_limit], `minute` = 150, `subject_kind` = manual | pass | DrawdownLimit states (peak equity - equity) / peak equity and passes while it is at most max_drawdown. |
| decision (control) | `approved` = true, `check.drawdown_limit.limit` = 0.06, `check.drawdown_limit.value` = 0.001, `minute` = 150, `subject_kind` = manual | `approved` = true, `check.drawdown_limit.limit` = 0.06, `check.drawdown_limit.value` = 0.001, `minute` = 150, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** DrawdownLimit states (peak equity - equity) / peak equity and passes while it is at most max_drawdown. Breaching max_drawdown also engages the kill switch (the drawdown halt of docs/09 §7), which flattens the position before its stop: the drawdown stops at 0.00065 and the second order fails both KillSwitch and DrawdownLimit. In the control run the stop is hit and the drawdown is 0.0010.

**Try changing:** the control run is this case with `policy.max_drawdown` = 0.06 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.drawdown_limit --dump <kind> --control` prints its rows.

<!-- case:risk.drawdown_limit end -->

<!-- case:risk.duplicate_intent begin -->
### `risk.duplicate_intent`

**An order whose idempotency key was already approved is refused**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** unit · **Case file:** `cases/risk/duplicate_intent.toml`

**Why a unit case:** The kernel gives every intent a fresh key (<run>:<plan>:entry:<n>, <run>:m:entry:<n>), so no configuration or command makes a run submit the same key twice. The unit function calls the gate three times with the keys given.

**Setup:** As risk.environment_refused: one manual market buy evaluated three times on one gate state, with keys case:m:entry:1, case:m:entry:1 and case:m:entry:2.

```bash
artha case run risk.duplicate_intent    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "approved": true,
    "check": {
      "bucket_closed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "bucket_envelope": {
        "limit": 22727.272727,
        "passed": true,
        "value": 5026.005
      },
      "daily_loss_limit": {
        "limit": 0.015,
        "passed": true,
        "value": 0.0
      },
      "drawdown_limit": {
        "limit": 0.06,
        "passed": true,
        "value": 0.0
      },
      "duplicate_intent": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "environment_refused": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "event_restricted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "gross_exposure": {
        "limit": 70000.0,
        "passed": true,
        "value": 5001.0
      },
      "halted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "insufficient_cash": {
        "limit": 100000.0,
        "passed": true,
        "value": 5026.005
      },
      "invalid_stop": {
        "limit": 3.0,
        "passed": true,
        "value": 101.0
      },
      "kill_switch": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "liquidity_cap": {
        "limit": 5000.0,
        "passed": true,
        "value": 100.0
      },
      "max_open_positions": {
        "limit": 8.0,
        "passed": true,
        "value": 1.0
      },
      "open_risk": {
        "limit": 2000.0,
        "passed": true,
        "value": 101.0
      },
      "order_rate": {
        "limit": 30.0,
        "passed": true,
        "value": 0.0
      },
      "outside_session": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "overnight_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": -350.0
      },
      "position_cap": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "price_below_min": {
        "limit": 5.0,
        "passed": true,
        "value": 50.01
      },
      "pump_risk": {
        "limit": 60.0,
        "passed": true,
        "value": 0.0
      },
      "sector_cap": {
        "limit": 30000.0,
        "passed": true,
        "value": 5001.0
      },
      "side_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "spread_wide": {
        "limit": 25.0,
        "passed": true,
        "value": 3.999999999999204
      },
      "stale_data": {
        "limit": 120.0,
        "passed": true,
        "value": 0.0
      },
      "symbol_concentration": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "zero_quantity": {
        "limit": 0.0,
        "passed": true,
        "value": 100.0
      }
    },
    "failed": [],
    "step": "first"
  },
  {
    "approved": false,
    "check": {
      "bucket_closed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "bucket_envelope": {
        "limit": 22727.272727,
        "passed": true,
        "value": 5026.005
      },
      "daily_loss_limit": {
        "limit": 0.015,
        "passed": true,
        "value": 0.0
      },
      "drawdown_limit": {
        "limit": 0.06,
        "passed": true,
        "value": 0.0
      },
      "duplicate_intent": {
        "limit": 0.0,
        "passed": false,
        "value": 1.0
      },
      "environment_refused": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "event_restricted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "gross_exposure": {
        "limit": 70000.0,
        "passed": true,
        "value": 5001.0
      },
      "halted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "insufficient_cash": {
        "limit": 100000.0,
        "passed": true,
        "value": 5026.005
      },
      "invalid_stop": {
        "limit": 3.0,
        "passed": true,
        "value": 101.0
      },
      "kill_switch": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "liquidity_cap": {
        "limit": 5000.0,
        "passed": true,
        "value": 100.0
      },
      "max_open_positions": {
        "limit": 8.0,
        "passed": true,
        "value": 1.0
      },
      "open_risk": {
        "limit": 2000.0,
        "passed": true,
        "value": 101.0
      },
      "order_rate": {
        "limit": 30.0,
        "passed": true,
        "value": 1.0
      },
      "outside_session": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "overnight_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": -350.0
      },
      "position_cap": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "price_below_min": {
        "limit": 5.0,
        "passed": true,
        "value": 50.01
      },
      "pump_risk": {
        "limit": 60.0,
        "passed": true,
        "value": 0.0
      },
      "sector_cap": {
        "limit": 30000.0,
        "passed": true,
        "value": 5001.0
      },
      "side_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "spread_wide": {
        "limit": 25.0,
        "passed": true,
        "value": 3.999999999999204
      },
      "stale_data": {
        "limit": 120.0,
        "passed": true,
        "value": 0.0
      },
      "symbol_concentration": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "zero_quantity": {
        "limit": 0.0,
        "passed": true,
        "value": 100.0
      }
    },
    "failed": [
      "duplicate_intent"
    ],
    "step": "same key"
  },
  {
    "approved": true,
    "check": {
      "bucket_closed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "bucket_envelope": {
        "limit": 22727.272727,
        "passed": true,
        "value": 5026.005
      },
      "daily_loss_limit": {
        "limit": 0.015,
        "passed": true,
        "value": 0.0
      },
      "drawdown_limit": {
        "limit": 0.06,
        "passed": true,
        "value": 0.0
      },
      "duplicate_intent": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "environment_refused": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "event_restricted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "gross_exposure": {
        "limit": 70000.0,
        "passed": true,
        "value": 5001.0
      },
      "halted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "insufficient_cash": {
        "limit": 100000.0,
        "passed": true,
        "value": 5026.005
      },
      "invalid_stop": {
        "limit": 3.0,
        "passed": true,
        "value": 101.0
      },
      "kill_switch": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "liquidity_cap": {
        "limit": 5000.0,
        "passed": true,
        "value": 100.0
      },
      "max_open_positions": {
        "limit": 8.0,
        "passed": true,
        "value": 1.0
      },
      "open_risk": {
        "limit": 2000.0,
        "passed": true,
        "value": 101.0
      },
      "order_rate": {
        "limit": 30.0,
        "passed": true,
        "value": 1.0
      },
      "outside_session": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "overnight_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": -350.0
      },
      "position_cap": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "price_below_min": {
        "limit": 5.0,
        "passed": true,
        "value": 50.01
      },
      "pump_risk": {
        "limit": 60.0,
        "passed": true,
        "value": 0.0
      },
      "sector_cap": {
        "limit": 30000.0,
        "passed": true,
        "value": 5001.0
      },
      "side_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "spread_wide": {
        "limit": 25.0,
        "passed": true,
        "value": 3.999999999999204
      },
      "stale_data": {
        "limit": 120.0,
        "passed": true,
        "value": 0.0
      },
      "symbol_concentration": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "zero_quantity": {
        "limit": 0.0,
        "passed": true,
        "value": 100.0
      }
    },
    "failed": [],
    "step": "new key"
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `approved` = true, `step` = first | `approved` = true, `step` = first | pass | the first order with a key is approved and its key is marked seen |
| unit (unit) | `approved` = false, `check.duplicate_intent.value` = 1, `failed` = [duplicate_intent], `step` = same key | `approved` = false, `check.duplicate_intent.value` = 1, `failed` = [duplicate_intent], `step` = same key | pass | the same key again fails DuplicateIntent |
| unit (unit) | `approved` = true, `step` = new key | `approved` = true, `step` = new key | pass | a new key passes |

**Why:** The gate marks a key seen when it approves an order and fails DuplicateIntent for a key it has seen, so a retried submission cannot open a second position.

<!-- case:risk.duplicate_intent end -->

<!-- case:risk.environment_refused begin -->
### `risk.environment_refused`

**A live environment is refused before any order reaches the gate**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** unit · **Case file:** `cases/risk/environment_refused.toml`

**Why a unit case:** Phase 1 has no live environment: a configuration with env = live is refused when the kernel is built (docs/02 §7), so no run can bring an order to the gate's EnvironmentRefused check. The unit function builds both kernels and calls the gate with a paper and a live order.

**Setup:** A $100,000 flat account at 10:00 on 2025-01-02; a manual market buy of 100 shares of symbol 3 at $50.01 with a stop at $49.00.

```bash
artha case run risk.environment_refused    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "constructed": true,
    "env": "paper",
    "error": null,
    "step": "kernel"
  },
  {
    "constructed": false,
    "env": "live",
    "error": "environment refused: live trading is not available",
    "step": "kernel"
  },
  {
    "approved": true,
    "check": {
      "bucket_closed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "bucket_envelope": {
        "limit": 22727.272727,
        "passed": true,
        "value": 5026.005
      },
      "daily_loss_limit": {
        "limit": 0.015,
        "passed": true,
        "value": 0.0
      },
      "drawdown_limit": {
        "limit": 0.06,
        "passed": true,
        "value": 0.0
      },
      "duplicate_intent": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "environment_refused": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "event_restricted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "gross_exposure": {
        "limit": 70000.0,
        "passed": true,
        "value": 5001.0
      },
      "halted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "insufficient_cash": {
        "limit": 100000.0,
        "passed": true,
        "value": 5026.005
      },
      "invalid_stop": {
        "limit": 3.0,
        "passed": true,
        "value": 101.0
      },
      "kill_switch": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "liquidity_cap": {
        "limit": 5000.0,
        "passed": true,
        "value": 100.0
      },
      "max_open_positions": {
        "limit": 8.0,
        "passed": true,
        "value": 1.0
      },
      "open_risk": {
        "limit": 2000.0,
        "passed": true,
        "value": 101.0
      },
      "order_rate": {
        "limit": 30.0,
        "passed": true,
        "value": 0.0
      },
      "outside_session": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "overnight_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": -350.0
      },
      "position_cap": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "price_below_min": {
        "limit": 5.0,
        "passed": true,
        "value": 50.01
      },
      "pump_risk": {
        "limit": 60.0,
        "passed": true,
        "value": 0.0
      },
      "sector_cap": {
        "limit": 30000.0,
        "passed": true,
        "value": 5001.0
      },
      "side_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "spread_wide": {
        "limit": 25.0,
        "passed": true,
        "value": 3.999999999999204
      },
      "stale_data": {
        "limit": 120.0,
        "passed": true,
        "value": 0.0
      },
      "symbol_concentration": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "zero_quantity": {
        "limit": 0.0,
        "passed": true,
        "value": 100.0
      }
    },
    "failed": [],
    "step": "gate paper"
  },
  {
    "approved": false,
    "check": {
      "bucket_closed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "bucket_envelope": {
        "limit": 22727.272727,
        "passed": true,
        "value": 5026.005
      },
      "daily_loss_limit": {
        "limit": 0.015,
        "passed": true,
        "value": 0.0
      },
      "drawdown_limit": {
        "limit": 0.06,
        "passed": true,
        "value": 0.0
      },
      "duplicate_intent": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "environment_refused": {
        "limit": 0.0,
        "passed": false,
        "value": 1.0
      },
      "event_restricted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "gross_exposure": {
        "limit": 70000.0,
        "passed": true,
        "value": 5001.0
      },
      "halted": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "insufficient_cash": {
        "limit": 100000.0,
        "passed": true,
        "value": 5026.005
      },
      "invalid_stop": {
        "limit": 3.0,
        "passed": true,
        "value": 101.0
      },
      "kill_switch": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "liquidity_cap": {
        "limit": 5000.0,
        "passed": true,
        "value": 100.0
      },
      "max_open_positions": {
        "limit": 8.0,
        "passed": true,
        "value": 1.0
      },
      "open_risk": {
        "limit": 2000.0,
        "passed": true,
        "value": 101.0
      },
      "order_rate": {
        "limit": 30.0,
        "passed": true,
        "value": 0.0
      },
      "outside_session": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "overnight_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": -350.0
      },
      "position_cap": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "price_below_min": {
        "limit": 5.0,
        "passed": true,
        "value": 50.01
      },
      "pump_risk": {
        "limit": 60.0,
        "passed": true,
        "value": 0.0
      },
      "sector_cap": {
        "limit": 30000.0,
        "passed": true,
        "value": 5001.0
      },
      "side_not_allowed": {
        "limit": 0.0,
        "passed": true,
        "value": 0.0
      },
      "spread_wide": {
        "limit": 25.0,
        "passed": true,
        "value": 3.999999999999204
      },
      "stale_data": {
        "limit": 120.0,
        "passed": true,
        "value": 0.0
      },
      "symbol_concentration": {
        "limit": 10000.0,
        "passed": true,
        "value": 5001.0
      },
      "zero_quantity": {
        "limit": 0.0,
        "passed": true,
        "value": 100.0
      }
    },
    "failed": [
      "environment_refused"
    ],
    "step": "gate live"
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `constructed` = true, `env` = paper, `step` = kernel | `constructed` = true, `env` = paper, `step` = kernel | pass | a paper configuration builds a kernel |
| unit (unit) | `constructed` = false, `env` = live, `step` = kernel | `constructed` = false, `env` = live, `step` = kernel | pass | a live configuration is refused when the kernel is built |
| unit (unit) | `approved` = true, `check.environment_refused.passed` = true, `step` = gate paper | `approved` = true, `check.environment_refused.passed` = true, `step` = gate paper | pass | the gate passes EnvironmentRefused for a paper order |
| unit (unit) | `approved` = false, `check.environment_refused.value` = 1, `failed` = [environment_refused], `step` = gate live | `approved` = false, `check.environment_refused.value` = 1, `failed` = [environment_refused], `step` = gate live | pass | the gate fails EnvironmentRefused (value 1, limit 0) for a live order, as a second line of defence |

**Why:** EnvironmentRefused is the first check of the gate and fails for any order whose environment is live. The kernel refuses a live configuration before it starts, so the check is a second line of defence that no run can reach.

<!-- case:risk.environment_refused end -->

<!-- case:risk.event_restricted begin -->
### `risk.event_restricted`

**An entry after a restricted catalyst on the symbol the same day is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/event_restricted.toml`

**Setup:** As risk.pump_risk, one session earlier: on the first rally session (offset 6) of the pump_classic script symbol 5 has a promotion catalyst before the open; a manual buy of 100 shares (stop $0.50) is sent at 10:30. min_price, max_spread_bps and pump_block are relaxed so that only the event check binds.

```bash
artha case run risk.event_restricted    # the expectations, pass or fail, and the output hash
artha case run risk.event_restricted --dump decision    # the rows behind them, as JSON lines
artha case run risk.event_restricted --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 6 10:30 — risk decision 1 on a manual subject: rejected by `event_restricted` (value 1, limit 0)

**Every check of risk decision 1** (rejected, day 6 10:30, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 0.6121 | 0.1 | pass |
| 11 | `pump_risk` | 47.6564 | 100 | pass |
| 12 | `event_restricted` | 1 | 0 | **fail** |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 1121 | 3 | pass |
| 15 | `insufficient_cash` | 61.5161 | 100000 | pass |
| 16 | `bucket_envelope` | 61.5161 | 13636.3636 | pass |
| 17 | `position_cap` | 61.21 | 10000 | pass |
| 18 | `symbol_concentration` | 61.21 | 10000 | pass |
| 19 | `sector_cap` | 61.21 | 30000 | pass |
| 20 | `gross_exposure` | 61.21 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 11.21 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 2239 | pass |
| 24 | `spread_wide` | 123.2843 | 500 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -320 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.event_restricted.limit` = 0, `check.event_restricted.value` = 1, `day_offset` = 6, `failed` = [event_restricted], `subject_kind` = manual | `approved` = false, `check.event_restricted.limit` = 0, `check.event_restricted.value` = 1, `day_offset` = 6, `failed` = [event_restricted], `subject_kind` = manual | pass | EventRestricted counts the symbol's catalysts of a restricted kind since the session began and passes only at 0 |
| decision (control) | `approved` = true, `check.event_restricted.value` = 0, `day_offset` = 6, `subject_kind` = manual | `approved` = true, `check.event_restricted.value` = 0, `day_offset` = 6, `subject_kind` = manual | pass | with no restricted kinds the same order passes |
| truth | `catalyst` = {min: 1}, `day_offset` = 6, `episode` = rally, `symbol` = 5 | `catalyst` = 2010100006, `day_offset` = 6, `episode` = rally, `symbol` = 5 | pass | the truth of offset 6 is the first rally day of the script, with its catalyst |

**Why:** restricted_catalysts defaults to offering and promotion; one promotion catalyst on symbol 5 this session gives a count of 1, so the order is rejected. With restricted_catalysts = [] it passes.

**Try changing:** the control run is this case with `policy.restricted_catalysts` = [] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.event_restricted --dump <kind> --control` prints its rows.

<!-- case:risk.event_restricted end -->

<!-- case:risk.gross_exposure begin -->
### `risk.gross_exposure`

**An entry that would push gross exposure past its cap is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/gross_exposure.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 120 shares is sent at 10:00 with max_gross_frac lowered to 0.05.

![Scripted path of risk.gross_exposure: price against minute of session, fills in red](../assets/cases/risk.gross_exposure.svg)

```bash
artha case run risk.gross_exposure    # the expectations, pass or fail, and the output hash
artha case run risk.gross_exposure --dump decision    # the rows behind them, as JSON lines
artha case run risk.gross_exposure --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `gross_exposure` (value 6001.2, limit 5000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 120 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 6031.206 | 100000 | pass |
| 16 | `bucket_envelope` | 6031.206 | 22727.2727 | pass |
| 17 | `position_cap` | 6001.2 | 10000 | pass |
| 18 | `symbol_concentration` | 6001.2 | 10000 | pass |
| 19 | `sector_cap` | 6001.2 | 30000 | pass |
| 20 | `gross_exposure` | 6001.2 | 5000 | **fail** |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 121.2 | 2000 | pass |
| 23 | `liquidity_cap` | 120 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.gross_exposure.limit` = 5000, `check.gross_exposure.value` = 6001.2, `failed` = [gross_exposure], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.gross_exposure.limit` = 5000, `check.gross_exposure.value` = 6001.2, `failed` = [gross_exposure], `minute` = 30, `subject_kind` = manual | pass | GrossExposure compares committed gross exposure plus this notional with max_gross_frac x equity. |
| decision (control) | `approved` = true, `check.gross_exposure.limit` = 70000, `check.gross_exposure.value` = 6001.2, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.gross_exposure.limit` = 70000, `check.gross_exposure.value` = 6001.2, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** GrossExposure compares committed gross exposure plus this notional with max_gross_frac x equity.

**Try changing:** the control run is this case with `policy.max_gross_frac` = 0.7 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.gross_exposure --dump <kind> --control` prints its rows.

<!-- case:risk.gross_exposure end -->

<!-- case:risk.halted begin -->
### `risk.halted`

**An entry on a halted symbol is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/halted.toml`

**Setup:** Symbol 3 is flat at $50.00 and halted from 09:55 to 10:10 (a halt script). A manual buy is sent at 10:00, during the halt.

![Scripted path of risk.halted: price against minute of session, fills in red](../assets/cases/risk.halted.svg)

```bash
artha case run risk.halted    # the expectations, pass or fail, and the output hash
artha case run risk.halted --dump decision    # the rows behind them, as JSON lines
artha case run risk.halted --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `halted` (value 1, limit 0)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 240 | 3600 | pass |
| 6 | `halted` | 1 | 0 | **fail** |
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
| decision | `approved` = false, `check.halted.limit` = 0, `check.halted.value` = 1, `failed` = [halted], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.halted.limit` = 0, `check.halted.value` = 1, `failed` = [halted], `minute` = 30, `subject_kind` = manual | pass | Halted fails for an entry while the symbol is halted (value 1, limit 0). |
| decision (control) | `approved` = true, `check.halted.limit` = 0, `check.halted.value` = 0, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.halted.limit` = 0, `check.halted.value` = 0, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** Halted fails for an entry while the symbol is halted (value 1, limit 0). max_data_age_s is raised to 3600 so that the quote's age during the halt (240 s) does not also fail StaleData.

**Try changing:** the control run is this case with `market.scripts` = [{day_offset: 0, symbol: 3, type: path, waypoints: [[0, 50], [390, 50]]}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.halted --dump <kind> --control` prints its rows.

<!-- case:risk.halted end -->

<!-- case:risk.insufficient_cash begin -->
### `risk.insufficient_cash`

**An entry that needs more cash than is available is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/insufficient_cash.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 2,500 shares is sent at 10:00 with $100,000 of cash. The exposure caps and the open bucket's weight are raised so that only the cash check binds.

![Scripted path of risk.insufficient_cash: price against minute of session, fills in red](../assets/cases/risk.insufficient_cash.svg)

```bash
artha case run risk.insufficient_cash    # the expectations, pass or fail, and the output hash
artha case run risk.insufficient_cash --dump decision    # the rows behind them, as JSON lines
artha case run risk.insufficient_cash --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `insufficient_cash` (value 125650.125, limit 100000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 2500 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 125650.125 | 100000 | **fail** |
| 16 | `bucket_envelope` | 125650.125 | 1000000 | pass |
| 17 | `position_cap` | 125025 | 200000 | pass |
| 18 | `symbol_concentration` | 125025 | 200000 | pass |
| 19 | `sector_cap` | 125025 | 200000 | pass |
| 20 | `gross_exposure` | 125025 | 200000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 2525 | 100000 | pass |
| 23 | `liquidity_cap` | 2500 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.insufficient_cash.limit` = 100000, `check.insufficient_cash.value` = 125650.125, `failed` = [insufficient_cash], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.insufficient_cash.limit` = 100000, `check.insufficient_cash.value` = 125650.125, `failed` = [insufficient_cash], `minute` = 30, `subject_kind` = manual | pass | InsufficientCash compares qty x (max(E x (1 + market_buffer), reservation) + commission) with the available cash. |
| decision (control) | `approved` = true, `check.insufficient_cash.limit` = 200000, `check.insufficient_cash.value` = 125650.125, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.insufficient_cash.limit` = 200000, `check.insufficient_cash.value` = 125650.125, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** InsufficientCash compares qty x (max(E x (1 + market_buffer), reservation) + commission) with the available cash. Need = 2,500 x (50.01 x 1.005 rounded up to the micro-dollar) = $125,650.125 against $100,000 available; the control run starts with $200,000.

**Try changing:** the control run is this case with `starting_cash` = 200000 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.insufficient_cash --dump <kind> --control` prints its rows.

<!-- case:risk.insufficient_cash end -->

<!-- case:risk.invalid_stop begin -->
### `risk.invalid_stop`

**An entry whose stop is above the entry price is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/invalid_stop.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 100 shares with a 'stop' at $50.50, above the price, is sent at 10:00.

![Scripted path of risk.invalid_stop: price against minute of session, fills in red](../assets/cases/risk.invalid_stop.svg)

```bash
artha case run risk.invalid_stop    # the expectations, pass or fail, and the output hash
artha case run risk.invalid_stop --dump decision    # the rows behind them, as JSON lines
artha case run risk.invalid_stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `invalid_stop` (value -49, limit 3), `open_risk` (value 5001, limit 2000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 14 | `invalid_stop` | -49 | 3 | **fail** |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 5001 | 30000 | pass |
| 20 | `gross_exposure` | 5001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 5001 | 2000 | **fail** |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.invalid_stop.limit` = 3, `check.invalid_stop.value` = -49, `failed` = [invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.invalid_stop.limit` = 3, `check.invalid_stop.value` = -49, `failed` = [invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | pass | InvalidStop passes when the stop is below the entry price E by at least min_stop_ticks (3) ticks |
| decision (control) | `approved` = true, `check.invalid_stop.limit` = 3, `check.invalid_stop.value` = 101, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.invalid_stop.limit` = 3, `check.invalid_stop.value` = 101, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** InvalidStop passes when the stop is below the entry price E by at least min_stop_ticks (3) ticks; the value is the distance in ticks. The stop is 49 ticks above E = $50.01; with no valid stop the planned loss per share is the whole price, so OpenRisk ($5,001 against $2,000) fails as well.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.invalid_stop --dump <kind> --control` prints its rows.

<!-- case:risk.invalid_stop end -->

<!-- case:risk.kill_switch begin -->
### `risk.kill_switch`

**An entry while the kill switch is engaged is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/kill_switch.toml`

**Setup:** Symbol 3 is flat at $50.00. The kill switch is engaged by command at 09:50; a manual market buy of 100 shares (stop $49.00) follows at 10:00.

![Scripted path of risk.kill_switch: price against minute of session, fills in red](../assets/cases/risk.kill_switch.svg)

```bash
artha case run risk.kill_switch    # the expectations, pass or fail, and the output hash
artha case run risk.kill_switch --dump decision    # the rows behind them, as JSON lines
artha case run risk.kill_switch --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `kill_switch` (value 1, limit 0)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 1 | 0 | **fail** |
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
| decision | `approved` = false, `check.kill_switch.limit` = 0, `check.kill_switch.value` = 1, `failed` = [kill_switch], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.kill_switch.limit` = 0, `check.kill_switch.value` = 1, `failed` = [kill_switch], `minute` = 30, `subject_kind` = manual | pass | KillSwitch fails while the switch is engaged (value 1, limit 0) |
| decision (control) | `approved` = true, `check.kill_switch.limit` = 0, `check.kill_switch.value` = 0, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.kill_switch.limit` = 0, `check.kill_switch.value` = 0, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** KillSwitch fails while the switch is engaged (value 1, limit 0); without the command the same order passes.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.kill_switch --dump <kind> --control` prints its rows.

<!-- case:risk.kill_switch end -->

<!-- case:risk.liquidity_cap begin -->
### `risk.liquidity_cap`

**An entry larger than the liquidity cap is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/liquidity_cap.toml`

**Setup:** Symbol 3 is flat at $50.00. A buy of 100 shares is sent at 10:00 with max_adv_frac lowered to 0.000001.

![Scripted path of risk.liquidity_cap: price against minute of session, fills in red](../assets/cases/risk.liquidity_cap.svg)

```bash
artha case run risk.liquidity_cap    # the expectations, pass or fail, and the output hash
artha case run risk.liquidity_cap --dump decision    # the rows behind them, as JSON lines
artha case run risk.liquidity_cap --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `liquidity_cap` (value 100, limit 9)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 23 | `liquidity_cap` | 100 | 9 | **fail** |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.liquidity_cap.limit` = 9, `check.liquidity_cap.value` = 100, `failed` = [liquidity_cap], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.liquidity_cap.limit` = 9, `check.liquidity_cap.value` = 100, `failed` = [liquidity_cap], `minute` = 30, `subject_kind` = manual | pass | LiquidityCap passes while qty is at most floor(max_adv_frac x ADV20). |
| decision (control) | `approved` = true, `check.liquidity_cap.limit` = 49902, `check.liquidity_cap.value` = 100, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.liquidity_cap.limit` = 49902, `check.liquidity_cap.value` = 100, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** LiquidityCap passes while qty is at most floor(max_adv_frac x ADV20). floor(0.000001 x ADV20) = 9 shares; with the default 0.005 the cap is 49,902 shares.

**Try changing:** the control run is this case with `policy.max_adv_frac` = 0.005 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.liquidity_cap --dump <kind> --control` prints its rows.

<!-- case:risk.liquidity_cap end -->

<!-- case:risk.max_open_positions begin -->
### `risk.max_open_positions`

**An entry beyond max_open_positions is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/max_open_positions.toml`

**Setup:** Symbols 3 and 4 are flat at $50.00 and $30.00. A buy of symbol 3 fills after 10:00; a buy of symbol 4 follows at 10:10. max_open_positions is 1.

![Scripted path of risk.max_open_positions: price against minute of session, fills in red](../assets/cases/risk.max_open_positions.svg)

```bash
artha case run risk.max_open_positions    # the expectations, pass or fail, and the output hash
artha case run risk.max_open_positions --dump decision    # the rows behind them, as JSON lines
artha case run risk.max_open_positions --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:10 — risk decision 2 on a manual subject: rejected by `max_open_positions` (value 2, limit 1)
- day 0 15:50 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 100 at 50 (reference 50, slippage 0 bp, fees 0.1556); its bar 15:50–15:51: open 50, high 50, low 50, close 50, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 4999.8444, settles on 2025-01-03; balances after: settled 95000, unsettled 4999.8444, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50, exit 50, net -0.1556, R -0.0016

**Every check of risk decision 2** (rejected, day 0 10:10, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 30.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 3016.005 | 95000 | pass |
| 16 | `bucket_envelope` | 8016.005 | 22727.2727 | pass |
| 17 | `position_cap` | 3001 | 10000 | pass |
| 18 | `symbol_concentration` | 3001 | 10000 | pass |
| 19 | `sector_cap` | 8001 | 30000 | pass |
| 20 | `gross_exposure` | 8001 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 1 | **fail** |
| 22 | `open_risk` | 201 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 16455 | pass |
| 24 | `spread_wide` | 6.6667 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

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
| 21 | `max_open_positions` | 1 | 1 | pass |
| 22 | `open_risk` | 101 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.max_open_positions.limit` = 1, `check.max_open_positions.value` = 2, `failed` = [max_open_positions], `minute` = 40, `subject_kind` = manual | `approved` = false, `check.max_open_positions.limit` = 1, `check.max_open_positions.value` = 2, `failed` = [max_open_positions], `minute` = 40, `subject_kind` = manual | pass | MaxOpenPositions counts open slots plus one for a symbol not yet held and passes while that is at most max_open_positions. |
| decision (control) | `approved` = true, `check.max_open_positions.limit` = 8, `check.max_open_positions.value` = 2, `minute` = 40, `subject_kind` = manual | `approved` = true, `check.max_open_positions.limit` = 8, `check.max_open_positions.value` = 2, `minute` = 40, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** MaxOpenPositions counts open slots plus one for a symbol not yet held and passes while that is at most max_open_positions. Symbol 3 is held (one slot) and symbol 4 is not, so the order would make 2 against a limit of 1.

**Try changing:** the control run is this case with `policy.max_open_positions` = 8 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.max_open_positions --dump <kind> --control` prints its rows.

<!-- case:risk.max_open_positions end -->

<!-- case:risk.open_risk begin -->
### `risk.open_risk`

**An entry whose planned loss would push open risk past its cap is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/open_risk.toml`

**Setup:** Symbol 3 is flat at $50.00. A buy of 100 shares with a stop at $49.00 is sent at 10:00; max_open_risk is 0.0005 ($50 of $100,000).

![Scripted path of risk.open_risk: price against minute of session, fills in red](../assets/cases/risk.open_risk.svg)

```bash
artha case run risk.open_risk    # the expectations, pass or fail, and the output hash
artha case run risk.open_risk --dump decision    # the rows behind them, as JSON lines
artha case run risk.open_risk --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `open_risk` (value 101, limit 50)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 22 | `open_risk` | 101 | 50 | **fail** |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.open_risk.limit` = 50, `check.open_risk.value` = 101, `failed` = [open_risk], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.open_risk.limit` = 50, `check.open_risk.value` = 101, `failed` = [open_risk], `minute` = 30, `subject_kind` = manual | pass | OpenRisk adds qty x (E - stop) to the committed risk and compares it with max_open_risk x equity. |
| decision (control) | `approved` = true, `check.open_risk.limit` = 2000, `check.open_risk.value` = 101, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.open_risk.limit` = 2000, `check.open_risk.value` = 101, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** OpenRisk adds qty x (E - stop) to the committed risk and compares it with max_open_risk x equity. 100 x (50.01 - 49.00) = $101 against 0.0005 x $100,000 = $50.

**Try changing:** the control run is this case with `policy.max_open_risk` = 0.02 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.open_risk --dump <kind> --control` prints its rows.

<!-- case:risk.open_risk end -->

<!-- case:risk.order_rate begin -->
### `risk.order_rate`

**An entry beyond max_orders_per_min in the same minute is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/order_rate.toml`

**Setup:** Symbol 3 is flat at $50.00. Two manual buys of 50 shares are sent at 10:00; max_orders_per_min is 1.

![Scripted path of risk.order_rate: price against minute of session, fills in red](../assets/cases/risk.order_rate.svg)

```bash
artha case run risk.order_rate    # the expectations, pass or fail, and the output hash
artha case run risk.order_rate --dump decision    # the rows behind them, as JSON lines
artha case run risk.order_rate --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — risk decision 2 on a manual subject: rejected by `order_rate` (value 1, limit 1)
- day 0 10:00 — order 1 (entry) buy market × 50: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 50: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 2513.0025; balances after: settled 100000, unsettled 0, reserved 2513.0025
- day 0 10:01 — fill of order 1 (entry): buy × 50 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -2513.0025; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -2500; balances after: settled 97500, unsettled 0, reserved 0
- day 0 15:50 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 50: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 50 at 50 (reference 50, slippage 0 bp, fees 0.0778); its bar 15:50–15:51: open 50, high 50, low 50, close 50, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 2499.9222, settles on 2025-01-03; balances after: settled 97500, unsettled 2499.9222, reserved 0
- day 0 15:51 — trade closed by session_end: 50 shares, entry 50, exit 50, net -0.0778, R -0.0016

**Every check of risk decision 2** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 50 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 2513.0025 | 97486.9975 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 2500.5 | 10000 | pass |
| 18 | `symbol_concentration` | 5013.5025 | 10000 | pass |
| 19 | `sector_cap` | 5013.5025 | 30000 | pass |
| 20 | `gross_exposure` | 5013.5025 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 113.5025 | 2000 | pass |
| 23 | `liquidity_cap` | 50 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 1 | 1 | **fail** |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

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
| 13 | `zero_quantity` | 50 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 2513.0025 | 100000 | pass |
| 16 | `bucket_envelope` | 2513.0025 | 22727.2727 | pass |
| 17 | `position_cap` | 2500.5 | 10000 | pass |
| 18 | `symbol_concentration` | 2500.5 | 10000 | pass |
| 19 | `sector_cap` | 2500.5 | 30000 | pass |
| 20 | `gross_exposure` | 2500.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 50.5 | 2000 | pass |
| 23 | `liquidity_cap` | 50 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 1 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.order_rate.limit` = 1, `check.order_rate.value` = 1, `failed` = [order_rate], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.order_rate.limit` = 1, `check.order_rate.value` = 1, `failed` = [order_rate], `minute` = 30, `subject_kind` = manual | pass | OrderRate counts approved orders in the last minute and passes while that count is below max_orders_per_min. |
| decision (control) | `approved` = true, `check.order_rate.limit` = 30, `check.order_rate.value` = 1, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.order_rate.limit` = 30, `check.order_rate.value` = 1, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** OrderRate counts approved orders in the last minute and passes while that count is below max_orders_per_min. The first order was approved and counts in the window; the second sees 1, not below 1.

**Try changing:** the control run is this case with `policy.max_orders_per_min` = 30 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.order_rate --dump <kind> --control` prints its rows.

<!-- case:risk.order_rate end -->

<!-- case:risk.outside_session begin -->
### `risk.outside_session`

**An entry outside the regular session is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/outside_session.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy is sent at 09:00, in the pre-market, with allow_premarket false.

![Scripted path of risk.outside_session: price against minute of session, fills in red](../assets/cases/risk.outside_session.svg)

```bash
artha case run risk.outside_session    # the expectations, pass or fail, and the output hash
artha case run risk.outside_session --dump decision    # the rows behind them, as JSON lines
artha case run risk.outside_session --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:00 — risk decision 1 on a manual subject: rejected by `outside_session` (value 1, limit 0), `bucket_closed` (value 1, limit 0), `bucket_envelope` (value 5027.01, limit 0)

**Every check of risk decision 1** (rejected, day 0 09:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 1 | 0 | **fail** |
| 8 | `bucket_closed` | 1 | 0 | **fail** |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 50.02 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 102 | 3 | pass |
| 15 | `insufficient_cash` | 5027.01 | 100000 | pass |
| 16 | `bucket_envelope` | 5027.01 | 0 | **fail** |
| 17 | `position_cap` | 5002 | 10000 | pass |
| 18 | `symbol_concentration` | 5002 | 10000 | pass |
| 19 | `sector_cap` | 5002 | 30000 | pass |
| 20 | `gross_exposure` | 5002 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 102 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 8 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -410 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.outside_session.limit` = 0, `check.outside_session.value` = 1, `failed` = [outside_session, bucket_closed, bucket_envelope], `minute` = -30, `subject_kind` = manual | `approved` = false, `check.outside_session.limit` = 0, `check.outside_session.value` = 1, `failed` = [outside_session, bucket_closed, bucket_envelope], `minute` = -30, `subject_kind` = manual | pass | OutsideSession passes only in the regular session (or the pre-market when allow_premarket is true). |
| decision (control) | `approved` = true, `check.outside_session.limit` = 0, `check.outside_session.value` = 0, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.outside_session.limit` = 0, `check.outside_session.value` = 0, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** OutsideSession passes only in the regular session (or the pre-market when allow_premarket is true). At 09:00 the pre-market bucket is disabled, so BucketClosed fails too and its envelope is $0.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.outside_session --dump <kind> --control` prints its rows.

<!-- case:risk.outside_session end -->

<!-- case:risk.overnight_not_allowed begin -->
### `risk.overnight_not_allowed`

**An entry that could still be open at flat_by is rejected while overnight holding is off**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/overnight_not_allowed.toml`

**Setup:** Symbol 3 is flat at $50.00. flat_by is moved to 15:00 and a manual buy is sent at 15:10, in the power-hour bucket before its entry cut-off.

![Scripted path of risk.overnight_not_allowed: price against minute of session, fills in red](../assets/cases/risk.overnight_not_allowed.svg)

```bash
artha case run risk.overnight_not_allowed    # the expectations, pass or fail, and the output hash
artha case run risk.overnight_not_allowed --dump decision    # the rows behind them, as JSON lines
artha case run risk.overnight_not_allowed --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 15:10 — risk decision 1 on a manual subject: rejected by `overnight_not_allowed` (value 10, limit 0)

**Every check of risk decision 1** (rejected, day 0 15:10, a manual subject), in the order the gate runs them:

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
| 16 | `bucket_envelope` | 5026.005 | 9090.9091 | pass |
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
| 27 | `overnight_not_allowed` | 10 | 0 | **fail** |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.overnight_not_allowed.limit` = 0, `check.overnight_not_allowed.value` = 10, `failed` = [overnight_not_allowed], `minute` = 340, `subject_kind` = manual | `approved` = false, `check.overnight_not_allowed.limit` = 0, `check.overnight_not_allowed.value` = 10, `failed` = [overnight_not_allowed], `minute` = 340, `subject_kind` = manual | pass | OvernightNotAllowed fails when the entry's last fill time is at or after flat_by (value: minutes past flat_by) unless allow_overnight is true. |
| decision (control) | `approved` = true, `check.overnight_not_allowed.limit` = 0, `check.overnight_not_allowed.value` = 10, `minute` = 340, `subject_kind` = manual | `approved` = true, `check.overnight_not_allowed.limit` = 0, `check.overnight_not_allowed.value` = 10, `minute` = 340, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** OvernightNotAllowed fails when the entry's last fill time is at or after flat_by (value: minutes past flat_by) unless allow_overnight is true. A manual order's last fill time is now, 15:10, which is 10 minutes past flat_by (15:00).

**Try changing:** the control run is this case with `policy.allow_overnight` = true (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.overnight_not_allowed --dump <kind> --control` prints its rows.

<!-- case:risk.overnight_not_allowed end -->

<!-- case:risk.position_cap begin -->
### `risk.position_cap`

**An entry whose notional exceeds the position cap is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/position_cap.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual market buy of 250 shares with a stop at $49.00 is sent at 10:00. max_symbol_frac is raised to 1 so that only the position cap binds.

![Scripted path of risk.position_cap: price against minute of session, fills in red](../assets/cases/risk.position_cap.svg)

```bash
artha case run risk.position_cap    # the expectations, pass or fail, and the output hash
artha case run risk.position_cap --dump decision    # the rows behind them, as JSON lines
artha case run risk.position_cap --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `position_cap` (value 12502.5, limit 10000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 250 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 12565.0125 | 100000 | pass |
| 16 | `bucket_envelope` | 12565.0125 | 22727.2727 | pass |
| 17 | `position_cap` | 12502.5 | 10000 | **fail** |
| 18 | `symbol_concentration` | 12502.5 | 100000 | pass |
| 19 | `sector_cap` | 12502.5 | 30000 | pass |
| 20 | `gross_exposure` | 12502.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 252.5 | 2000 | pass |
| 23 | `liquidity_cap` | 250 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.position_cap.limit` = 10000, `check.position_cap.value` = 12502.5, `failed` = [position_cap], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.position_cap.limit` = 10000, `check.position_cap.value` = 12502.5, `failed` = [position_cap], `minute` = 30, `subject_kind` = manual | pass | PositionCap compares the notional qty x E with max_position_frac x equity at the open. |
| decision (control) | `approved` = true, `check.position_cap.limit` = 20000, `check.position_cap.value` = 12502.5, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.position_cap.limit` = 20000, `check.position_cap.value` = 12502.5, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** PositionCap compares the notional qty x E with max_position_frac x equity at the open. 250 x 50.01 = $12,502.50 against 0.1 x $100,000 = $10,000.

**Try changing:** the control run is this case with `policy.max_position_frac` = 0.2 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.position_cap --dump <kind> --control` prints its rows.

<!-- case:risk.position_cap end -->

<!-- case:risk.price_below_min begin -->
### `risk.price_below_min`

**An entry below min_price is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/price_below_min.toml`

**Setup:** Symbol 3 is flat at $4.00. A manual buy of 100 shares (stop $3.90) is sent at 10:00.

![Scripted path of risk.price_below_min: price against minute of session, fills in red](../assets/cases/risk.price_below_min.svg)

```bash
artha case run risk.price_below_min    # the expectations, pass or fail, and the output hash
artha case run risk.price_below_min --dump decision    # the rows behind them, as JSON lines
artha case run risk.price_below_min --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `price_below_min` (value 4.01, limit 5)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 4.01 | 5 | **fail** |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 11 | 3 | pass |
| 15 | `insufficient_cash` | 403.005 | 100000 | pass |
| 16 | `bucket_envelope` | 403.005 | 22727.2727 | pass |
| 17 | `position_cap` | 401 | 10000 | pass |
| 18 | `symbol_concentration` | 401 | 10000 | pass |
| 19 | `sector_cap` | 401 | 30000 | pass |
| 20 | `gross_exposure` | 401 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 11 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 50 | 100 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.price_below_min.limit` = 5, `check.price_below_min.value` = 4.01, `failed` = [price_below_min], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.price_below_min.limit` = 5, `check.price_below_min.value` = 4.01, `failed` = [price_below_min], `minute` = 30, `subject_kind` = manual | pass | PriceBelowMin passes when the reference price E (the ask for a market order) is at least min_price ($5.00). |
| decision (control) | `approved` = true, `check.price_below_min.limit` = 1, `check.price_below_min.value` = 4.01, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.price_below_min.limit` = 1, `check.price_below_min.value` = 4.01, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** PriceBelowMin passes when the reference price E (the ask for a market order) is at least min_price ($5.00). max_spread_bps is raised to 100 in both runs: at $4.00 a one-cent tick is already 50 bps of spread.

**Try changing:** the control run is this case with `policy.min_price` = 1 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.price_below_min --dump <kind> --control` prints its rows.

<!-- case:risk.price_below_min end -->

<!-- case:risk.pump_risk begin -->
### `risk.pump_risk`

**An entry on a symbol whose pump score is at or above pump_block is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/pump_risk.toml`

**Setup:** Symbol 5, a nano cap in a 15-symbol universe, runs the pump_classic script: six quiet sessions, then three rally sessions with a promotion catalyst each. On the second rally session (offset 7) a manual buy of 100 shares (stop $1.00) is sent at 10:30. min_price, max_spread_bps and restricted_catalysts are relaxed so that only the pump check binds.

```bash
artha case run risk.pump_risk    # the expectations, pass or fail, and the output hash
artha case run risk.pump_risk --dump decision    # the rows behind them, as JSON lines
artha case run risk.pump_risk --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 7 10:30 — risk decision 1 on a manual subject: rejected by `pump_risk` (value 62.5325, limit 60)

**Every check of risk decision 1** (rejected, day 7 10:30, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 1.0651 | 0.1 | pass |
| 11 | `pump_risk` | 62.5325 | 60 | **fail** |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 7 | 3 | pass |
| 15 | `insufficient_cash` | 107.535 | 100000 | pass |
| 16 | `bucket_envelope` | 107.535 | 13636.3636 | pass |
| 17 | `position_cap` | 106.51 | 10000 | pass |
| 18 | `symbol_concentration` | 106.51 | 10000 | pass |
| 19 | `sector_cap` | 106.51 | 30000 | pass |
| 20 | `gross_exposure` | 106.51 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 6.51 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 3011 | pass |
| 24 | `spread_wide` | 121.8533 | 500 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -320 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.pump_risk.limit` = 60, `check.pump_risk.value` = {max: 62.5325, min: 62.5324}, `day_offset` = 7, `failed` = [pump_risk], `subject_kind` = manual | `approved` = false, `check.pump_risk.limit` = 60, `check.pump_risk.value` = 62.5325, `day_offset` = 7, `failed` = [pump_risk], `subject_kind` = manual | pass | PumpRisk passes while the symbol's pump score is below pump_block (60) |
| decision (control) | `approved` = true, `check.pump_risk.limit` = 100, `day_offset` = 7, `subject_kind` = manual | `approved` = true, `check.pump_risk.limit` = 100, `day_offset` = 7, `subject_kind` = manual | pass | with pump_block = 100 the same order passes |

**Why:** The screener's pump score of symbol 5 at 10:30 on offset 7 is 62.5, at or above pump_block = 60, so the order is rejected. With pump_block = 100 it passes.

**Try changing:** the control run is this case with `policy.pump_block` = 100 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.pump_risk --dump <kind> --control` prints its rows.

<!-- case:risk.pump_risk end -->

<!-- case:risk.sector_cap begin -->
### `risk.sector_cap`

**An entry that would push its sector past the sector cap is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/sector_cap.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 120 shares is sent at 10:00 with max_sector_frac lowered to 0.05.

![Scripted path of risk.sector_cap: price against minute of session, fills in red](../assets/cases/risk.sector_cap.svg)

```bash
artha case run risk.sector_cap    # the expectations, pass or fail, and the output hash
artha case run risk.sector_cap --dump decision    # the rows behind them, as JSON lines
artha case run risk.sector_cap --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `sector_cap` (value 6001.2, limit 5000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 120 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 6031.206 | 100000 | pass |
| 16 | `bucket_envelope` | 6031.206 | 22727.2727 | pass |
| 17 | `position_cap` | 6001.2 | 10000 | pass |
| 18 | `symbol_concentration` | 6001.2 | 10000 | pass |
| 19 | `sector_cap` | 6001.2 | 5000 | **fail** |
| 20 | `gross_exposure` | 6001.2 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 121.2 | 2000 | pass |
| 23 | `liquidity_cap` | 120 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.sector_cap.limit` = 5000, `check.sector_cap.value` = 6001.2, `failed` = [sector_cap], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.sector_cap.limit` = 5000, `check.sector_cap.value` = 6001.2, `failed` = [sector_cap], `minute` = 30, `subject_kind` = manual | pass | SectorCap compares the exposure of the symbol's sector plus this notional with max_sector_frac x equity. |
| decision (control) | `approved` = true, `check.sector_cap.limit` = 30000, `check.sector_cap.value` = 6001.2, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.sector_cap.limit` = 30000, `check.sector_cap.value` = 6001.2, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** SectorCap compares the exposure of the symbol's sector plus this notional with max_sector_frac x equity.

**Try changing:** the control run is this case with `policy.max_sector_frac` = 0.3 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.sector_cap --dump <kind> --control` prints its rows.

<!-- case:risk.sector_cap end -->

<!-- case:risk.side_not_allowed begin -->
### `risk.side_not_allowed`

**A short sale is rejected while allow_short is false**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/side_not_allowed.toml`

**Setup:** Symbol 3 is flat at $50.00 and nothing is held. A manual market sell of 100 shares (a short, stop $51.00) is sent at 10:00.

![Scripted path of risk.side_not_allowed: price against minute of session, fills in red](../assets/cases/risk.side_not_allowed.svg)

```bash
artha case run risk.side_not_allowed    # the expectations, pass or fail, and the output hash
artha case run risk.side_not_allowed --dump decision    # the rows behind them, as JSON lines
artha case run risk.side_not_allowed --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `side_not_allowed` (value 1, limit 0), `invalid_stop` (value -99, limit 3), `open_risk` (value 5001, limit 2000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 9 | `side_not_allowed` | 1 | 0 | **fail** |
| 10 | `price_below_min` | 50.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | -99 | 3 | **fail** |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 5001 | 30000 | pass |
| 20 | `gross_exposure` | 5001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 5001 | 2000 | **fail** |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.side_not_allowed.limit` = 0, `check.side_not_allowed.value` = 1, `failed` = [side_not_allowed, invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.side_not_allowed.limit` = 0, `check.side_not_allowed.value` = 1, `failed` = [side_not_allowed, invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | pass | SideNotAllowed fails for a short entry unless allow_short is true. The stop of a short is above the price |
| decision (control) | `approved` = false, `check.side_not_allowed.passed` = true, `failed` = [invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.side_not_allowed.passed` = true, `failed` = [invalid_stop, open_risk], `minute` = 30, `subject_kind` = manual | pass | with allow_short = true SideNotAllowed passes, but the gate's stop and risk rules are long-only (short selling is out of scope in Phase 1, docs/01), so the order is still rejected |

**Why:** SideNotAllowed fails for a short entry unless allow_short is true. The stop of a short is above the price; the gate's InvalidStop and OpenRisk rules treat every entry as long, so they fail too. Short selling is out of scope in Phase 1 (docs/01 §3), and the control run shows that switching allow_short on does not make a short tradable: see findings.md.

**Try changing:** the control run is this case with `policy.allow_short` = true (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.side_not_allowed --dump <kind> --control` prints its rows.

<!-- case:risk.side_not_allowed end -->

<!-- case:risk.spread_wide begin -->
### `risk.spread_wide`

**An entry while the spread is wider than max_spread_bps is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/spread_wide.toml`

**Setup:** Symbol 3 is flat at $50.00 and its quoted spread is set to 40 bps for the day (a spread script). A manual buy is sent at 10:00.

![Scripted path of risk.spread_wide: price against minute of session, fills in red](../assets/cases/risk.spread_wide.svg)

```bash
artha case run risk.spread_wide    # the expectations, pass or fail, and the output hash
artha case run risk.spread_wide --dump decision    # the rows behind them, as JSON lines
artha case run risk.spread_wide --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `spread_wide` (value 48, limit 25)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 50.12 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 112 | 3 | pass |
| 15 | `insufficient_cash` | 5037.06 | 100000 | pass |
| 16 | `bucket_envelope` | 5037.06 | 22727.2727 | pass |
| 17 | `position_cap` | 5012 | 10000 | pass |
| 18 | `symbol_concentration` | 5012 | 10000 | pass |
| 19 | `sector_cap` | 5012 | 30000 | pass |
| 20 | `gross_exposure` | 5012 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 112 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 48 | 25 | **fail** |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.spread_wide.limit` = 25, `check.spread_wide.value` = 48, `failed` = [spread_wide], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.spread_wide.limit` = 25, `check.spread_wide.value` = 48, `failed` = [spread_wide], `minute` = 30, `subject_kind` = manual | pass | SpreadWide passes while the quote's spread in bps is at most max_spread_bps (25). |
| decision (control) | `approved` = true, `check.spread_wide.limit` = 25, `check.spread_wide.value` = 4, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.spread_wide.limit` = 25, `check.spread_wide.value` = 4, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** SpreadWide passes while the quote's spread in bps is at most max_spread_bps (25). The script sets the base spread to 40 bps; the market widens it early in the session (docs/05 §7), so at 10:00 the quote is $0.24 wide on $50, 48 bps.

**Try changing:** the control run is this case with `market.scripts` = [{day_offset: 0, symbol: 3, type: path, waypoints: [[0, 50], [390, 50]]}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.spread_wide --dump <kind> --control` prints its rows.

<!-- case:risk.spread_wide end -->

<!-- case:risk.stale_data begin -->
### `risk.stale_data`

**An entry on a symbol whose last bar is older than max_data_age_s is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/stale_data.toml`

**Setup:** Symbol 3 is flat at $50.00; its bars from 09:50 to 10:05 are withheld (a stale script). A manual buy is sent at 10:00.

![Scripted path of risk.stale_data: price against minute of session, fills in red](../assets/cases/risk.stale_data.svg)

```bash
artha case run risk.stale_data    # the expectations, pass or fail, and the output hash
artha case run risk.stale_data --dump decision    # the rows behind them, as JSON lines
artha case run risk.stale_data --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `stale_data` (value 600, limit 120)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 600 | 120 | **fail** |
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
| decision | `approved` = false, `check.stale_data.limit` = 120, `check.stale_data.value` = 600, `failed` = [stale_data], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.stale_data.limit` = 120, `check.stale_data.value` = 600, `failed` = [stale_data], `minute` = 30, `subject_kind` = manual | pass | StaleData takes the older of the quote's and the features' age and passes while it is at most max_data_age_s (120 s). |
| decision (control) | `approved` = true, `check.stale_data.limit` = 120, `check.stale_data.value` = 0, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.stale_data.limit` = 120, `check.stale_data.value` = 0, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** StaleData takes the older of the quote's and the features' age and passes while it is at most max_data_age_s (120 s). At 10:00 the last bar of symbol 3 closed at 09:50, so the quote is 600 s old.

**Try changing:** the control run is this case with `market.scripts` = [{day_offset: 0, symbol: 3, type: path, waypoints: [[0, 50], [390, 50]]}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.stale_data --dump <kind> --control` prints its rows.

<!-- case:risk.stale_data end -->

<!-- case:risk.symbol_concentration begin -->
### `risk.symbol_concentration`

**An entry that would concentrate too much of equity in one symbol is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/symbol_concentration.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 250 shares is sent at 10:00. max_position_frac is raised to 1 so that only the symbol cap binds.

![Scripted path of risk.symbol_concentration: price against minute of session, fills in red](../assets/cases/risk.symbol_concentration.svg)

```bash
artha case run risk.symbol_concentration    # the expectations, pass or fail, and the output hash
artha case run risk.symbol_concentration --dump decision    # the rows behind them, as JSON lines
artha case run risk.symbol_concentration --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `symbol_concentration` (value 12502.5, limit 10000)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 250 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 12565.0125 | 100000 | pass |
| 16 | `bucket_envelope` | 12565.0125 | 22727.2727 | pass |
| 17 | `position_cap` | 12502.5 | 100000 | pass |
| 18 | `symbol_concentration` | 12502.5 | 10000 | **fail** |
| 19 | `sector_cap` | 12502.5 | 30000 | pass |
| 20 | `gross_exposure` | 12502.5 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 252.5 | 2000 | pass |
| 23 | `liquidity_cap` | 250 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.symbol_concentration.limit` = 10000, `check.symbol_concentration.value` = 12502.5, `failed` = [symbol_concentration], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.symbol_concentration.limit` = 10000, `check.symbol_concentration.value` = 12502.5, `failed` = [symbol_concentration], `minute` = 30, `subject_kind` = manual | pass | SymbolConcentration compares the symbol's exposure plus this notional with max_symbol_frac x equity. |
| decision (control) | `approved` = true, `check.symbol_concentration.limit` = 20000, `check.symbol_concentration.value` = 12502.5, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.symbol_concentration.limit` = 20000, `check.symbol_concentration.value` = 12502.5, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** SymbolConcentration compares the symbol's exposure plus this notional with max_symbol_frac x equity.

**Try changing:** the control run is this case with `policy.max_symbol_frac` = 0.2 (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.symbol_concentration --dump <kind> --control` prints its rows.

<!-- case:risk.symbol_concentration end -->

<!-- case:risk.zero_quantity begin -->
### `risk.zero_quantity`

**An entry for zero shares is rejected**

**Shows:** [docs/09-portfolio-and-risk.md#5-risk-gate](../09-portfolio-and-risk.md#5-risk-gate) · **Level:** run · **Case file:** `cases/risk/zero_quantity.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 0 shares is sent at 10:00.

![Scripted path of risk.zero_quantity: price against minute of session, fills in red](../assets/cases/risk.zero_quantity.svg)

```bash
artha case run risk.zero_quantity    # the expectations, pass or fail, and the output hash
artha case run risk.zero_quantity --dump decision    # the rows behind them, as JSON lines
artha case run risk.zero_quantity --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: rejected by `zero_quantity` (value 0, limit 0)

**Every check of risk decision 1** (rejected, day 0 10:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 0 | 0 | **fail** |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 0 | 100000 | pass |
| 16 | `bucket_envelope` | 0 | 22727.2727 | pass |
| 17 | `position_cap` | 0 | 10000 | pass |
| 18 | `symbol_concentration` | 0 | 10000 | pass |
| 19 | `sector_cap` | 0 | 30000 | pass |
| 20 | `gross_exposure` | 0 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 0 | 2000 | pass |
| 23 | `liquidity_cap` | 0 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.zero_quantity.limit` = 0, `check.zero_quantity.value` = 0, `failed` = [zero_quantity], `minute` = 30, `subject_kind` = manual | `approved` = false, `check.zero_quantity.limit` = 0, `check.zero_quantity.value` = 0, `failed` = [zero_quantity], `minute` = 30, `subject_kind` = manual | pass | ZeroQuantity passes only for a positive quantity. |
| decision (control) | `approved` = true, `check.zero_quantity.limit` = 0, `check.zero_quantity.value` = 100, `minute` = 30, `subject_kind` = manual | `approved` = true, `check.zero_quantity.limit` = 0, `check.zero_quantity.value` = 100, `minute` = 30, `subject_kind` = manual | pass | the same order passes when the limit is not breached |

**Why:** ZeroQuantity passes only for a positive quantity.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}] (its `[control]` table). The rows marked (control) above are its results; `artha case run risk.zero_quantity --dump <kind> --control` prints its rows.

<!-- case:risk.zero_quantity end -->

