# Cases: fills

The simulated broker fills orders against each minute's bar by fixed rules ([10 §3](../10-paper-execution.md#3-fill-rules)). The rules are deliberately pessimistic, because a backtest that fills too kindly invents an edge. In short:

- Fills are evaluated at each minute's close, for each working order, against the bar that just closed. An order never fills in the step that created it. A bar row is timed by the minute it starts, so the bar that fills an order sent at the 10:00 step is the bar 10:00–10:01, and the fill is stamped 10:01.
- **Market:** a buy pays `min(h, o + half + imp)`, where `half` is half the previous minute's spread and `imp` the square-root impact of [10 §4](../10-paper-execution.md#4-costs). A sell gets `max(l, o − half − imp)`. Every price is rounded to the tick *against the account*.
- **Limit:** fills only when it is marketable at the open, or when the market trades a full tick *through* the limit. A touch is not enough, because a resting order at the touch is assumed not to be reached.
- **Stop:** a gap through the stop fills at the open, however far below the stop that is. A stop triggered inside the bar fills at `S − half − imp − stop_slip`, kept inside the bar.
- **Stop-limit:** fills at the trigger plus costs if that is within the limit and the bar. A market that opens above the limit leaves it resting as a limit.
- **Same bar:** when stop and target are both reachable in one bar, the stop wins. An order cannot fill during a halt or on a bar with no trades, and fills at most `max_participation` (10 %) of a bar's volume.

The scripted cases use straight-line price paths, so every price on the page can be recomputed from the formula and the bar shown beside the fill.

**Try it yourself** (each edit was run when this page was written):

- `fill.market` with `policy.exec.impact_coeff = 2.8` (four times the default 0.7): the entry fills at 50.04 instead of 50.03, and its slippage rises from 6 to 8 bp.
- `fill.stop` with `policy.exec.stop_slippage_bps = 50`: the stop fills at 49.00 instead of 49.01. `S − half − imp − stop_slip` would be lower still, so the price is held at the bar's low. A stop never fills outside the bar.
- `fill.stop_gap` with a stop at 46 instead of 49 (edit the manual order's `stop_px`): the price bottoms at 47, never reaches the stop, and the position is closed at flat_by (15:50) at 47.00 for −0.75 R, because R is now measured against the wider stop.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:fill.creating_bar begin -->
### `fill.creating_bar`

**An order does not fill on the bar in which it was created**

**Shows:** [docs/10-paper-execution.md#3-fill-rules](../10-paper-execution.md#3-fill-rules) · **Level:** run · **Case file:** `cases/fill/creating_bar.toml`

**Setup:** Symbol 3 rises from $50.00 at 10:00. A limit buy at $53.00, marketable at once, is sent at 10:00.

![Scripted path of fill.creating_bar: price against minute of session, fills in red](../assets/cases/fill.creating_bar.svg)

```bash
artha case run fill.creating_bar    # the expectations, pass or fail, and the output hash
artha case run fill.creating_bar --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.creating_bar --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 53 × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5300; balances after: settled 100000, unsettled 0, reserved 5300
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50.03 (reference 50, slippage 6 bp, fees 0); its bar 10:00–10:01: open 50.01, high 50.05, low 50.01, close 50.05, volume 4634
- day 0 10:01 — ledger `release`: reserved -5300; balances after: settled 100000, unsettled 0, reserved 0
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
| 10 | `price_below_min` | 53 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 400 | 3 | pass |
| 15 | `insufficient_cash` | 5326.5 | 100000 | pass |
| 16 | `bucket_envelope` | 5326.5 | 22727.2727 | pass |
| 17 | `position_cap` | 5300 | 10000 | pass |
| 18 | `symbol_concentration` | 5300 | 10000 | pass |
| 19 | `sector_cap` | 5300 | 30000 | pass |
| 20 | `gross_exposure` | 5300 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 400 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `after_order_min` = 1, `minute` = 31, `order_created_minute` = 30, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | `after_order_min` = 1, `minute` = 31, `order_created_minute` = 30, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | pass | the first fill is on the bar after the order's creating bar |

**Why:** The order is created at the 10:00 step; the fill rules skip an order created at this step, so its first fill is on the 10:01 bar.

<!-- case:fill.creating_bar end -->

<!-- case:fill.halt begin -->
### `fill.halt`

**Nothing fills while the symbol is halted**

**Shows:** [docs/10-paper-execution.md#37-halts-and-session-end](../10-paper-execution.md#37-halts-and-session-end) · **Level:** run · **Case file:** `cases/fill/halt.toml`

**Setup:** Symbol 3 dips from $50.00 at 10:00 to $49.00 at 10:15 and recovers to $50.00 by 10:45. A limit buy at $49.50 rests from 10:00. In the main run the symbol is halted from 10:01 to 10:50, across the whole dip; the control run has no halt.

![Scripted path of fill.halt: price against minute of session, fills in red](../assets/cases/fill.halt.svg)

```bash
artha case run fill.halt    # the expectations, pass or fail, and the output hash
artha case run fill.halt --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.halt --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 49.5 × 100: new → cancelled (flat by)
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → cancelled (parent cancelled)
- day 0 10:00 — ledger `reserve`: reserved 4950; balances after: settled 100000, unsettled 0, reserved 4950
- day 0 15:50 — ledger `release`: reserved -4950; balances after: settled 100000, unsettled 0, reserved 0

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 3600 | pass |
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
| fill | `role` = entry, `symbol` = 3, rows: 0 | no fill row with role="entry", symbol=3 (0 fill rows in the run), rows: 0 | pass | no fill: the dip below the limit happens while the symbol is halted |
| order | `filled_qty` = 0, `order_kind` = limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `filled_qty` = 0, `order_kind` = limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the limit entry is cancelled at flat_by, unfilled |
| fill (control) | `minute` = 38, `px` = 49.5, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = -100, `symbol` = 3 | `minute` = 38, `px` = 49.5, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = -100, `symbol` = 3 | pass | without the halt the same limit fills at $49.50 |

**Why:** During a halt nothing fills and nothing triggers: the dip happens inside the halt, so the main run's limit never fills, while the control run fills at $49.50.

**Try changing:** the control run is this case with `market.scripts` = [{day_offset: 0, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [45, 49], [60, 49], [75, 50], [390, 50]]}] (its `[control]` table). The rows marked (control) above are its results; `artha case run fill.halt --dump <kind> --control` prints its rows.

<!-- case:fill.halt end -->

<!-- case:fill.impact begin -->
### `fill.impact`

**Impact grows with the square root of the size**

**Shows:** [docs/10-paper-execution.md#4-costs](../10-paper-execution.md#4-costs) · **Level:** run · **Case file:** `cases/fill/impact.toml`

**Setup:** Symbol 3 is held at $500.00 until 10:00, then rises 50 cents a minute (a high price, so that impact is many ticks). A market buy of 10 shares is sent at 10:00; the control run buys 40 shares at the same moment. The position limits are relaxed in both runs.

![Scripted path of fill.impact: price against minute of session, fills in red](../assets/cases/fill.impact.svg)

```bash
artha case run fill.impact    # the expectations, pass or fail, and the output hash
artha case run fill.impact --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.impact --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 10: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 490 × 10: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5025.9045; balances after: settled 100000, unsettled 0, reserved 5025.9045
- day 0 10:01 — fill of order 1 (entry): buy × 10 at 500.23 (reference 500, slippage 4.6 bp, fees 0); its bar 10:00–10:01: open 500.13, high 500.5, low 500.13, close 500.5, volume 4634
- day 0 10:01 — ledger `release`: reserved -5025.9045; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5002.3; balances after: settled 94997.7, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 10: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 10 at 530 (reference 530, slippage 0 bp, fees 0.149); its bar 15:50–15:51: open 530, high 530, low 530, close 530, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 5299.851, settles on 2025-01-03; balances after: settled 94997.7, unsettled 5299.851, reserved 0
- day 0 15:51 — trade closed by session_end: 10 shares, entry 500.23, exit 530, net 297.551, R 2.9086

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
| 10 | `price_below_min` | 500.09 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 10 | 0 | pass |
| 14 | `invalid_stop` | 1009 | 3 | pass |
| 15 | `insufficient_cash` | 5025.9045 | 100000 | pass |
| 16 | `bucket_envelope` | 5025.9045 | 22727.2727 | pass |
| 17 | `position_cap` | 5000.9 | 100000 | pass |
| 18 | `symbol_concentration` | 5000.9 | 100000 | pass |
| 19 | `sector_cap` | 5000.9 | 30000 | pass |
| 20 | `gross_exposure` | 5000.9 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 100.9 | 2000 | pass |
| 23 | `liquidity_cap` | 10 | 49902 | pass |
| 24 | `spread_wide` | 3.6 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `minute` = 31, `px` = 500.23, `qty` = 10, `ref_px` = 500, `role` = entry, `slippage_bps` = 4.6, `symbol` = 3 | `minute` = 31, `px` = 500.23, `qty` = 10, `ref_px` = 500, `role` = entry, `slippage_bps` = 4.6, `symbol` = 3 | pass | 10 shares: half spread plus a small impact |
| fill (control) | `minute` = 31, `px` = 500.24, `qty` = 40, `ref_px` = 500, `role` = entry, `slippage_bps` = 4.8, `symbol` = 3 | `minute` = 31, `px` = 500.24, `qty` = 40, `ref_px` = 500, `role` = entry, `slippage_bps` = 4.8, `symbol` = 3 | pass | 40 shares: the impact term is twice as large (sqrt(4)), one tick more |

**Why:** imp = 0.7 x sigma_day x sqrt(qty / adv20) x px: four times the size gives twice the impact per share, so the control fill is worse.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 40, side: buy, stop_px: 490, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}] (its `[control]` table). The rows marked (control) above are its results; `artha case run fill.impact --dump <kind> --control` prints its rows.

<!-- case:fill.impact end -->

<!-- case:fill.limit_through begin -->
### `fill.limit_through`

**A buy limit fills at its limit once the price trades a tick through it**

**Shows:** [docs/10-paper-execution.md#32-limit-entry-or-take-profit](../10-paper-execution.md#32-limit-entry-or-take-profit) · **Level:** run · **Case file:** `cases/fill/limit_through.toml`

**Setup:** Symbol 3 is flat at $50.00 until 10:00, then falls 10 cents a minute to $47.00 at 10:30. A limit buy of 100 shares at $49.55 (stop $47.00) rests from 10:00.

![Scripted path of fill.limit_through: price against minute of session, fills in red](../assets/cases/fill.limit_through.svg)

```bash
artha case run fill.limit_through    # the expectations, pass or fail, and the output hash
artha case run fill.limit_through --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.limit_through --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 49.55 × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 47 × 100: held → new → filled
- day 0 10:00 — ledger `reserve`: reserved 4955; balances after: settled 100000, unsettled 0, reserved 4955
- day 0 10:05 — fill of order 1 (entry): buy × 100 at 49.55 (reference 50, slippage -90 bp, fees 0); its bar 10:04–10:05: open 49.58, high 49.58, low 49.5, close 49.5, volume 12585
- day 0 10:05 — ledger `release`: reserved -4955; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:05 — ledger `buy`: settled -4955; balances after: settled 95045, unsettled 0, reserved 0
- day 0 10:30 — fill of order 2 (stop_loss): sell × 100 at 47 (reference 47, slippage 0 bp, fees 0.1473); its bar 10:29–10:30: open 47.08, high 47.08, low 47, close 47, volume 16065
- day 0 10:30 — ledger `sell`: unsettled 4699.8527, settles on 2025-01-03; balances after: settled 95045, unsettled 4699.8527, reserved 0
- day 0 10:30 — trade closed by stop: 100 shares, entry 49.55, exit 47, net -255.1473, R -1.0006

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
| 10 | `price_below_min` | 49.55 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 255 | 3 | pass |
| 15 | `insufficient_cash` | 4979.775 | 100000 | pass |
| 16 | `bucket_envelope` | 4979.775 | 22727.2727 | pass |
| 17 | `position_cap` | 4955 | 10000 | pass |
| 18 | `symbol_concentration` | 4955 | 10000 | pass |
| 19 | `sector_cap` | 4955 | 30000 | pass |
| 20 | `gross_exposure` | 4955 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 255 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `minute` = 35, `px` = 49.55, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = -90, `symbol` = 3 | `minute` = 35, `px` = 49.55, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = -90, `symbol` = 3 | pass | fills at exactly its limit on the first bar that trades a tick through it |
| order | `filled_qty` = 100, `order_kind` = limit, `px` = 49.55, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | `filled_qty` = 100, `order_kind` = limit, `px` = 49.55, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | pass | the limit entry rests, then fills |

**Why:** The limit is not marketable at the open (o + half > L); it fills at L on the first bar whose low is at or below L - tick.

<!-- case:fill.limit_through end -->

<!-- case:fill.limit_touched begin -->
### `fill.limit_touched`

**A buy limit whose price is only touched does not fill**

**Shows:** [docs/10-paper-execution.md#32-limit-entry-or-take-profit](../10-paper-execution.md#32-limit-entry-or-take-profit) · **Level:** run · **Case file:** `cases/fill/limit_touched.toml`

**Setup:** Symbol 3 falls from $50.00 at 10:00 to exactly $49.50 at 10:20 and climbs back to $50.00 by 10:40. A limit buy at $49.50 rests from 10:00.

![Scripted path of fill.limit_touched: price against minute of session, fills in red](../assets/cases/fill.limit_touched.svg)

```bash
artha case run fill.limit_touched    # the expectations, pass or fail, and the output hash
artha case run fill.limit_touched --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.limit_touched --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy limit at 49.5 × 100: new → cancelled (flat by)
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → cancelled (parent cancelled)
- day 0 10:00 — ledger `reserve`: reserved 4950; balances after: settled 100000, unsettled 0, reserved 4950
- day 0 15:50 — ledger `release`: reserved -4950; balances after: settled 100000, unsettled 0, reserved 0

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
| fill | `role` = entry, `symbol` = 3, rows: 0 | no fill row with role="entry", symbol=3 (0 fill rows in the run), rows: 0 | pass | no entry fill: the low reaches the limit but never a tick below it |
| order | `filled_qty` = 0, `order_kind` = limit, `px` = 49.5, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `filled_qty` = 0, `order_kind` = limit, `px` = 49.5, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the unfilled limit is cancelled at flat_by (15:50) |

**Why:** A touch at the limit is assumed not to reach a resting order (queue position): the low never goes below L - tick, so the order never fills and expires at the close.

<!-- case:fill.limit_touched end -->

<!-- case:fill.market begin -->
### `fill.market`

**A market buy fills on the next bar at the open plus half the spread and impact, kept inside the bar**

**Shows:** [docs/10-paper-execution.md#31-market](../10-paper-execution.md#31-market) · **Level:** run · **Case file:** `cases/fill/market.toml`

**Setup:** Symbol 3 is flat at $50.00 until 10:00, then rises 5 cents a minute to $53.00 at 11:00, with no noise. A manual market buy of 100 shares (stop $49.00) is sent at 10:00.

![Scripted path of fill.market: price against minute of session, fills in red](../assets/cases/fill.market.svg)

```bash
artha case run fill.market    # the expectations, pass or fail, and the output hash
artha case run fill.market --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.market --keep    # store the run so the console can open it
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
| fill | `after_order_min` = 1, `minute` = 31, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | `after_order_min` = 1, `minute` = 31, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | pass | fills on the 10:01 bar at min(h, o + half + imp), rounded up to the tick; slippage is measured from the mid at decision time |
| order | `filled_qty` = 100, `reason` = {absent: true}, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | `filled_qty` = 100, `reason` = –, `role` = entry, `statuses` = [new, filled], `symbol` = 3 | pass | the market entry goes new -> filled |

**Why:** The order is created at 10:00 and fills on the 10:01 bar: min(h, o + half + imp), rounded up to the tick.

<!-- case:fill.market end -->

<!-- case:fill.partial begin -->
### `fill.partial`

**A market buy larger than the participation cap fills in parts over several bars**

**Shows:** [docs/10-paper-execution.md#36-quantity-and-partial-fills](../10-paper-execution.md#36-quantity-and-partial-fills) · **Level:** run · **Case file:** `cases/fill/partial.toml`

**Setup:** Symbol 3 is flat at $50.00 and trades at 1 % of its usual volume (a volume script). A market buy of 100 shares is sent at 10:00.

![Scripted path of fill.partial: price against minute of session, fills in red](../assets/cases/fill.partial.svg)

```bash
artha case run fill.partial    # the expectations, pass or fail, and the output hash
artha case run fill.partial --dump order --symbol 3    # the rows behind them, as JSON lines
artha case run fill.partial --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → partially_filled → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 4 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 46
- day 0 10:01 — ledger `release`: reserved -201.0402; balances after: settled 100000, unsettled 0, reserved 4824.9648
- day 0 10:01 — ledger `buy`: settled -200; balances after: settled 99800, unsettled 0, reserved 4824.9648
- day 0 10:02 — fill of order 1 (entry): buy × 29 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:01–10:02: open 50, high 50, low 50, close 50, volume 296
- day 0 10:02 — ledger `release`: reserved -1457.5414; balances after: settled 99800, unsettled 0, reserved 3367.4234
- day 0 10:02 — ledger `buy`: settled -1450; balances after: settled 98350, unsettled 0, reserved 3367.4234
- day 0 10:03 — fill of order 1 (entry): buy × 9 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:02–10:03: open 50, high 50, low 50, close 50, volume 93
- day 0 10:03 — ledger `release`: reserved -452.3404; balances after: settled 98350, unsettled 0, reserved 2915.0829
- day 0 10:03 — ledger `buy`: settled -450; balances after: settled 97900, unsettled 0, reserved 2915.0829
- day 0 10:04 — fill of order 1 (entry): buy × 16 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:03–10:04: open 50, high 50, low 50, close 50, volume 166
- day 0 10:04 — ledger `release`: reserved -804.1608; balances after: settled 97900, unsettled 0, reserved 2110.9221
- day 0 10:04 — ledger `buy`: settled -800; balances after: settled 97100, unsettled 0, reserved 2110.9221
- day 0 10:05 — fill of order 1 (entry): buy × 12 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:04–10:05: open 50, high 50, low 50, close 50, volume 126
- day 0 10:05 — ledger `release`: reserved -603.1206; balances after: settled 97100, unsettled 0, reserved 1507.8015
- day 0 10:05 — ledger `buy`: settled -600; balances after: settled 96500, unsettled 0, reserved 1507.8015
- day 0 10:06 — fill of order 1 (entry): buy × 15 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:05–10:06: open 50, high 50, low 50, close 50, volume 158
- day 0 10:06 — ledger `release`: reserved -753.9008; balances after: settled 96500, unsettled 0, reserved 753.9008
- day 0 10:06 — ledger `buy`: settled -750; balances after: settled 95750, unsettled 0, reserved 753.9008
- day 0 10:07 — fill of order 1 (entry): buy × 8 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:06–10:07: open 50, high 50, low 50, close 50, volume 80
- day 0 10:07 — ledger `release`: reserved -402.0804; balances after: settled 95750, unsettled 0, reserved 351.8204
- day 0 10:07 — ledger `buy`: settled -400; balances after: settled 95350, unsettled 0, reserved 351.8204
- day 0 10:08 — fill of order 1 (entry): buy × 7 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:07–10:08: open 50, high 50, low 50, close 50, volume 138
- day 0 10:08 — ledger `release`: reserved -351.8204; balances after: settled 95350, unsettled 0, reserved 0
- day 0 10:08 — ledger `buy`: settled -350; balances after: settled 95000, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → partially_filled → filled
- day 0 15:51 — fill of order 3 (exit): sell × 16 at 50 (reference 50, slippage 0 bp, fees 0.0249); its bar 15:50–15:51: open 50, high 50, low 50, close 50, volume 166
- day 0 15:51 — ledger `sell`: unsettled 799.9751, settles on 2025-01-03; balances after: settled 95000, unsettled 799.9751, reserved 0
- day 0 15:52 — fill of order 3 (exit): sell × 17 at 50 (reference 50, slippage 0 bp, fees 0.0265); its bar 15:51–15:52: open 50, high 50, low 50, close 50, volume 176
- day 0 15:52 — ledger `sell`: unsettled 849.9735, settles on 2025-01-03; balances after: settled 95000, unsettled 1649.9487, reserved 0
- day 0 15:53 — fill of order 3 (exit): sell × 16 at 50 (reference 50, slippage 0 bp, fees 0.0249); its bar 15:52–15:53: open 50, high 50, low 50, close 50, volume 163
- day 0 15:53 — ledger `sell`: unsettled 799.9751, settles on 2025-01-03; balances after: settled 95000, unsettled 2449.9238, reserved 0
- day 0 15:54 — fill of order 3 (exit): sell × 25 at 50 (reference 50, slippage 0 bp, fees 0.0389); its bar 15:53–15:54: open 50, high 50, low 50, close 50, volume 250
- day 0 15:54 — ledger `sell`: unsettled 1249.9611, settles on 2025-01-03; balances after: settled 95000, unsettled 3699.8849, reserved 0
- day 0 15:55 — fill of order 3 (exit): sell × 14 at 50 (reference 50, slippage 0 bp, fees 0.0218); its bar 15:54–15:55: open 50, high 50, low 50, close 50, volume 141
- day 0 15:55 — ledger `sell`: unsettled 699.9782, settles on 2025-01-03; balances after: settled 95000, unsettled 4399.8631, reserved 0
- … and 3 more steps of the same kind (`--dump` prints every row).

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
| order | `filled_qty` = 100, `role` = entry, `statuses` = [new, partially_filled, filled], `symbol` = 3 | `filled_qty` = 100, `role` = entry, `statuses` = [new, partially_filled, filled], `symbol` = 3 | pass | the entry goes new -> partially_filled -> filled |
| fill | `minute` = 31, `px` = 50, `qty` = 4, `ref_px` = 50, `role` = entry, `slippage_bps` = 0, `symbol` = 3 | `minute` = 31, `px` = 50, `qty` = 4, `ref_px` = 50, `role` = entry, `slippage_bps` = 0, `symbol` = 3 | pass | the first part is capped at floor(0.1 x v) of the 10:01 bar |
| fill | `role` = entry, `symbol` = 3, rows: {min: 5} | `role` = entry, `symbol` = 3, rows: 8 | pass | the entry completes over several bars |

**Why:** Each bar can fill at most floor(0.1 x v) shares; the order is partially filled bar by bar until its quantity is complete.

<!-- case:fill.partial end -->

<!-- case:fill.same_bar begin -->
### `fill.same_bar`

**Stop and target both reachable in one bar: the stop fills and the target is cancelled**

**Shows:** [docs/10-paper-execution.md#35-same-bar-ambiguity](../10-paper-execution.md#35-same-bar-ambiguity) · **Level:** unit · **Case file:** `cases/fill/same_bar.toml`

**Why a unit case:** The mock market's minute bars are far narrower than any plan's stop-to-target distance: a search over 600 scripted range-break paths at the largest allowed noise (1.0) found no bar that reached both. The unit function runs the paper broker on a constructed bracket and bar.

**Setup:** A paper broker with a quote of $9.99 / $10.01. A bracket of 100 shares: a market entry, a stop at $9.80 and a target at $10.50 (one OCO group). Bar 1: o 10.00 h 10.10 l 9.90 c 10.05. Bar 2: o 10.00 h 10.60 l 9.70 c 10.00.

```bash
artha case run fill.same_bar    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "bar": {
      "c": 10.05,
      "h": 10.1,
      "l": 9.9,
      "o": 10.0
    },
    "event": "fill",
    "px": 10.01,
    "qty": 100,
    "role": "entry",
    "step": "bar 1"
  },
  {
    "bar": {
      "c": 10.0,
      "h": 10.6,
      "l": 9.7,
      "o": 10.0
    },
    "event": "fill",
    "px": 9.78,
    "qty": 100,
    "role": "stop_loss",
    "step": "bar 2"
  },
  {
    "event": "order",
    "filled_qty": 100,
    "reason": null,
    "role": "entry",
    "status": "filled",
    "step": "final"
  },
  {
    "event": "order",
    "filled_qty": 100,
    "reason": null,
    "role": "stop_loss",
    "status": "filled",
    "step": "final"
  },
  {
    "event": "order",
    "filled_qty": 0,
    "reason": "oco: stop triggered",
    "role": "take_profit",
    "status": "cancelled",
    "step": "final"
  },
  {
    "event": "position",
    "qty": 0,
    "step": "final"
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `px` = 10.01, `qty` = 100, `role` = entry, `step` = bar 1 | `px` = 10.01, `qty` = 100, `role` = entry, `step` = bar 1 | pass | the market entry fills on the first bar |
| unit (unit) | `bar` = {c: 10, h: 10.6, l: 9.7, o: 10}, `px` = 9.78, `qty` = 100, `role` = stop_loss, `step` = bar 2 | `bar` = {c: 10, h: 10.6, l: 9.7, o: 10}, `px` = 9.78, `qty` = 100, `role` = stop_loss, `step` = bar 2 | pass | on a bar with l <= S and h >= G + tick the stop fills, inside the bar: max(l, S - half - imp - stop_slip) rounded down |
| unit (unit) | `role` = take_profit, `step` = bar 2, rows: 0 | `role` = take_profit, `step` = final, rows: 0 | pass | the target does not fill |
| unit (unit) | `event` = order, `filled_qty` = 0, `reason` = oco: stop triggered, `role` = take_profit, `status` = cancelled, `step` = final | `event` = order, `filled_qty` = 0, `reason` = oco: stop triggered, `role` = take_profit, `status` = cancelled, `step` = final | pass | the target is cancelled as the stop's OCO sibling |
| unit (unit) | `event` = position, `qty` = 0, `step` = final | `event` = position, `qty` = 0, `step` = final | pass | the position is flat |

**Why:** A minute bar cannot show which of its high and low came first. The conservative reading is that the stop was hit first: the stop fills at max(9.70, 9.80 - 0.01 - 0 - 0.0049) = 9.7851, rounded down to $9.78, and the target is cancelled with reason oco.

<!-- case:fill.same_bar end -->

<!-- case:fill.stop begin -->
### `fill.stop`

**A protective stop triggered inside a bar fills below the stop by half the spread, impact and the stop slippage**

**Shows:** [docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s](../10-paper-execution.md#33-stop-stop-loss-sell-at-s) · **Level:** run · **Case file:** `cases/fill/stop.toml`

**Setup:** Symbol 3 is flat at $50.00 until 10:30, then falls 20 cents a minute to $48.00 at 10:40. A market buy of 100 shares with a stop at $49.05 is sent at 10:00.

![Scripted path of fill.stop: price against minute of session, fills in red](../assets/cases/fill.stop.svg)

```bash
artha case run fill.stop    # the expectations, pass or fail, and the output hash
artha case run fill.stop --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.stop --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49.05 × 100: held → new → filled
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:35 — fill of order 2 (stop_loss): sell × 100 at 49.01 (reference 49.05, slippage 8.1549 bp, fees 0.1528); its bar 10:34–10:35: open 49.15, high 49.15, low 49, close 49, volume 7779
- day 0 10:35 — ledger `sell`: unsettled 4900.8472, settles on 2025-01-03; balances after: settled 95000, unsettled 4900.8472, reserved 0
- day 0 10:35 — trade closed by stop: 100 shares, entry 50, exit 49.01, net -99.1528, R -1.0437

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
| 14 | `invalid_stop` | 96 | 3 | pass |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 5001 | 30000 | pass |
| 20 | `gross_exposure` | 5001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 96 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `minute` = 65, `px` = 49.01, `qty` = 100, `ref_px` = 49.05, `role` = stop_loss, `slippage_bps` = 8.1549, `symbol` = 3 | `minute` = 65, `px` = 49.01, `qty` = 100, `ref_px` = 49.05, `role` = stop_loss, `slippage_bps` = 8.1549, `symbol` = 3 | pass | the stop fills at max(l, S - half - imp - stop_slip) on the bar whose low crosses it |
| trade | `entry_px` = 50, `exit` = stop, `exit_px` = 49.01, `net` = -99.1528, `r` = -1.0437, `symbol` = 3 | `entry_px` = 50, `exit` = stop, `exit_px` = 49.01, `net` = -99.1528, `r` = -1.0437, `symbol` = 3 | pass | the trade closes with exit reason stop |

**Why:** The stop triggers on the bar whose low reaches $49.05 and fills at max(l, S - half - imp - stop_slip), stop_slip = S x 5 bps.

<!-- case:fill.stop end -->

<!-- case:fill.stop_gap begin -->
### `fill.stop_gap`

**A stop gapped through after a halt fills at the reopening bar's open, far below the stop**

**Shows:** [docs/10-paper-execution.md#33-stop-stop-loss-sell-at-s](../10-paper-execution.md#33-stop-stop-loss-sell-at-s) · **Level:** run · **Case file:** `cases/fill/stop_gap.toml`

**Setup:** Symbol 3 is flat at $50.00; it is halted from 10:30 to 10:45 while the path falls to $47.00. A position of 100 shares bought at 10:00 has its stop at $49.00.

![Scripted path of fill.stop_gap: price against minute of session, fills in red](../assets/cases/fill.stop_gap.svg)

```bash
artha case run fill.stop_gap    # the expectations, pass or fail, and the output hash
artha case run fill.stop_gap --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.stop_gap --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → filled
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:47 — fill of order 2 (stop_loss): sell × 100 at 47 (reference 49, slippage 408.1633 bp, fees 0.1473); its bar 10:46–10:47: open 47, high 47, low 47, close 47, volume 40767
- day 0 10:47 — ledger `sell`: unsettled 4699.8527, settles on 2025-01-03; balances after: settled 95000, unsettled 4699.8527, reserved 0
- day 0 10:47 — trade closed by stop: 100 shares, entry 50, exit 47, net -300.1473, R -3.0015

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 3600 | pass |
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
| fill | `minute` = 77, `px` = 47, `qty` = 100, `ref_px` = 49, `role` = stop_loss, `slippage_bps` = 408.1633, `symbol` = 3 | `minute` = 77, `px` = 47, `qty` = 100, `ref_px` = 49, `role` = stop_loss, `slippage_bps` = 408.1633, `symbol` = 3 | pass | after the halt the bar opens below the stop: the gap rule fills at the open, about 4 % below the stop |
| order | `filled_qty` = 100, `role` = stop_loss, `statuses` = [held, new, filled], `symbol` = 3 | `filled_qty` = 100, `role` = stop_loss, `statuses` = [held, new, filled], `symbol` = 3 | pass | the protective stop is held, becomes new when the entry fills, then fills |

**Why:** On the first bar after the halt the open is $47.00, at or below the stop: the gap rule fills at max(l, o - half - imp), far below the $49.00 stop.

<!-- case:fill.stop_gap end -->

<!-- case:fill.stop_limit_filled begin -->
### `fill.stop_limit_filled`

**A stop-limit breakout buy triggered inside a bar fills at the trigger plus half the spread and impact**

**Shows:** [docs/10-paper-execution.md#34-stop-limit-breakout-buy-trigger-t-limit-l--t](../10-paper-execution.md#34-stop-limit-breakout-buy-trigger-t-limit-l--t) · **Level:** run · **Case file:** `cases/fill/stop_limit_filled.toml`

**Setup:** Symbol 3 rises 5 cents a minute from $50.00 at 10:00. A stop-limit buy (trigger $50.50, limit $50.60, stop $49.00) rests from 10:00.

![Scripted path of fill.stop_limit_filled: price against minute of session, fills in red](../assets/cases/fill.stop_limit_filled.svg)

```bash
artha case run fill.stop_limit_filled    # the expectations, pass or fail, and the output hash
artha case run fill.stop_limit_filled --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.stop_limit_filled --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy stop_limit (stop 50.5, limit 50.6) × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5060; balances after: settled 100000, unsettled 0, reserved 5060
- day 0 10:11 — fill of order 1 (entry): buy × 100 at 50.53 (reference 50, slippage 106 bp, fees 0); its bar 10:10–10:11: open 50.51, high 50.55, low 50.51, close 50.55, volume 18338
- day 0 10:11 — ledger `release`: reserved -5060; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:11 — ledger `buy`: settled -5053; balances after: settled 94947, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 100 at 53 (reference 53, slippage 0 bp, fees 0.1639); its bar 15:50–15:51: open 53, high 53, low 53, close 53, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 5299.8361, settles on 2025-01-03; balances after: settled 94947, unsettled 5299.8361, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50.53, exit 53, net 246.8361, R 1.6133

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
| 10 | `price_below_min` | 50.5 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 150 | 3 | pass |
| 15 | `insufficient_cash` | 5075.25 | 100000 | pass |
| 16 | `bucket_envelope` | 5075.25 | 22727.2727 | pass |
| 17 | `position_cap` | 5050 | 10000 | pass |
| 18 | `symbol_concentration` | 5050 | 10000 | pass |
| 19 | `sector_cap` | 5050 | 30000 | pass |
| 20 | `gross_exposure` | 5050 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 150 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `minute` = 41, `px` = 50.53, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 106, `symbol` = 3 | `minute` = 41, `px` = 50.53, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 106, `symbol` = 3 | pass | the stop-limit fills at min(L, T + half + imp) on the bar whose high reaches the trigger |
| order | `limit` = 50.6, `order_kind` = stop_limit, `role` = entry, `statuses` = [new, filled], `stop` = 50.5, `symbol` = 3 | `limit` = 50.6, `order_kind` = stop_limit, `role` = entry, `statuses` = [new, filled], `stop` = 50.5, `symbol` = 3 | pass | the stop-limit entry rests, then fills |

**Why:** The bar whose high reaches $50.50 triggers the order; it fills at min(L, T + half + imp) because that is within the bar.

<!-- case:fill.stop_limit_filled end -->

<!-- case:fill.stop_limit_skipped begin -->
### `fill.stop_limit_skipped`

**A stop-limit buy whose market opens above the limit becomes a resting limit and does not fill**

**Shows:** [docs/10-paper-execution.md#34-stop-limit-breakout-buy-trigger-t-limit-l--t](../10-paper-execution.md#34-stop-limit-breakout-buy-trigger-t-limit-l--t) · **Level:** run · **Case file:** `cases/fill/stop_limit_skipped.toml`

**Setup:** Symbol 3 is flat at $50.00, halted from 10:30 to 10:45, and reopens at $52.00. A stop-limit buy (trigger $50.50, limit $50.60) rests from 10:00.

![Scripted path of fill.stop_limit_skipped: price against minute of session, fills in red](../assets/cases/fill.stop_limit_skipped.svg)

```bash
artha case run fill.stop_limit_skipped    # the expectations, pass or fail, and the output hash
artha case run fill.stop_limit_skipped --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.stop_limit_skipped --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy stop_limit (stop 50.5, limit 50.6) × 100: new → cancelled (flat by)
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → cancelled (parent cancelled)
- day 0 10:00 — ledger `reserve`: reserved 5060; balances after: settled 100000, unsettled 0, reserved 5060
- day 0 15:50 — ledger `release`: reserved -5060; balances after: settled 100000, unsettled 0, reserved 0

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.06 | pass |
| 5 | `stale_data` | 0 | 3600 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 50.5 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 150 | 3 | pass |
| 15 | `insufficient_cash` | 5075.25 | 100000 | pass |
| 16 | `bucket_envelope` | 5075.25 | 22727.2727 | pass |
| 17 | `position_cap` | 5050 | 10000 | pass |
| 18 | `symbol_concentration` | 5050 | 10000 | pass |
| 19 | `sector_cap` | 5050 | 30000 | pass |
| 20 | `gross_exposure` | 5050 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 150 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `role` = entry, `symbol` = 3, rows: 0 | no fill row with role="entry", symbol=3 (0 fill rows in the run), rows: 0 | pass | no entry fill: the market opened above the limit and never came back |
| order | `filled_qty` = 0, `order_kind` = stop_limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | `filled_qty` = 0, `order_kind` = stop_limit, `reason` = flat by, `role` = entry, `statuses` = [new, cancelled], `symbol` = 3 | pass | the triggered order rests as a limit at $50.60 until flat_by cancels it |

**Why:** The reopening bar opens through the trigger but beyond the limit (o + half > L): the order becomes a resting limit at $50.60, which the market never comes back to.

<!-- case:fill.stop_limit_skipped end -->

<!-- case:fill.tick_rounding_buy begin -->
### `fill.tick_rounding_buy`

**A buy fill price is rounded up to the tick**

**Shows:** [docs/10-paper-execution.md#3-fill-rules](../10-paper-execution.md#3-fill-rules) · **Level:** run · **Case file:** `cases/fill/tick_rounding_buy.toml`

**Setup:** As fill.market: symbol 3 rises from $50.00 at 10:00; a market buy of 100 shares is sent at 10:00.

![Scripted path of fill.tick_rounding_buy: price against minute of session, fills in red](../assets/cases/fill.tick_rounding_buy.svg)

```bash
artha case run fill.tick_rounding_buy    # the expectations, pass or fail, and the output hash
artha case run fill.tick_rounding_buy --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.tick_rounding_buy --keep    # store the run so the console can open it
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
| fill | `minute` = 31, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | `minute` = 31, `px` = 50.03, `qty` = 100, `ref_px` = 50, `role` = entry, `slippage_bps` = 6, `symbol` = 3 | pass | o + half + imp is between ticks; the buy pays the next tick up |

**Why:** o + half + imp is not on the tick; a buy is rounded up (against the account).

<!-- case:fill.tick_rounding_buy end -->

<!-- case:fill.tick_rounding_sell begin -->
### `fill.tick_rounding_sell`

**A sell fill price is rounded down to the tick**

**Shows:** [docs/10-paper-execution.md#3-fill-rules](../10-paper-execution.md#3-fill-rules) · **Level:** run · **Case file:** `cases/fill/tick_rounding_sell.toml`

**Setup:** Symbol 3 is flat at $50.00 until 10:00, then falls 2.5 cents a minute. 100 shares bought at 09:40 (stop $45.00) are closed by a close_position command at 10:30.

![Scripted path of fill.tick_rounding_sell: price against minute of session, fills in red](../assets/cases/fill.tick_rounding_sell.svg)

```bash
artha case run fill.tick_rounding_sell    # the expectations, pass or fail, and the output hash
artha case run fill.tick_rounding_sell --dump fill --symbol 3    # the rows behind them, as JSON lines
artha case run fill.tick_rounding_sell --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:40 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 09:40 — order 1 (entry) buy market × 100: new → filled
- day 0 09:40 — order 2 (stop_loss) sell stop at 45 × 100: held → new → cancelled (exit: Manual)
- day 0 09:40 — ledger `reserve`: reserved 5027.01; balances after: settled 100000, unsettled 0, reserved 5027.01
- day 0 09:41 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 09:40–09:41: open 50, high 50, low 50, close 50, volume 24361
- day 0 09:41 — ledger `release`: reserved -5027.01; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:41 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:30 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 10:30 — order 3 (exit) sell market × 100: new → filled
- day 0 10:31 — fill of order 3 (exit): sell × 100 at 49.23 (reference 49.25, slippage 4.0609 bp, fees 0.1535); its bar 10:30–10:31: open 49.24, high 49.24, low 49.23, close 49.23, volume 7350
- day 0 10:31 — ledger `sell`: unsettled 4922.8465, settles on 2025-01-03; balances after: settled 95000, unsettled 4922.8465, reserved 0
- day 0 10:31 — trade closed by manual: 100 shares, entry 50, exit 49.23, net -77.1535, R -0.1543

**Every check of risk decision 1** (approved, day 0 09:40, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 50.02 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 502 | 3 | pass |
| 15 | `insufficient_cash` | 5027.01 | 100000 | pass |
| 16 | `bucket_envelope` | 5027.01 | 22727.2727 | pass |
| 17 | `position_cap` | 5002 | 10000 | pass |
| 18 | `symbol_concentration` | 5002 | 10000 | pass |
| 19 | `sector_cap` | 5002 | 30000 | pass |
| 20 | `gross_exposure` | 5002 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 502 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 8 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -370 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| fill | `minute` = 61, `px` = 49.23, `qty` = 100, `ref_px` = 49.25, `role` = exit, `slippage_bps` = 4.0609, `symbol` = 3 | `minute` = 61, `px` = 49.23, `qty` = 100, `ref_px` = 49.25, `role` = exit, `slippage_bps` = 4.0609, `symbol` = 3 | pass | the exit sell receives max(l, o - half - imp) rounded down to the tick |
| trade | `entry_px` = 50, `exit` = manual, `exit_px` = 49.23, `r` = -0.1543, `symbol` = 3 | `entry_px` = 50, `exit` = manual, `exit_px` = 49.23, `r` = -0.1543, `symbol` = 3 | pass | the close_position command closes the trade with exit reason manual |

**Why:** The exit is a market sell: max(l, o - half - imp), rounded down to the tick (against the account).

<!-- case:fill.tick_rounding_sell end -->

