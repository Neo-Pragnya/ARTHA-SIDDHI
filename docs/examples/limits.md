# Cases: loss limits and the kill switch

Above the per-order risk checks sit three account-level brakes ([09 §5, Kill switch and loss limits](../09-portfolio-and-risk.md#kill-switch-and-loss-limits)):

- **Daily loss.** Once the day's loss passes `max_daily_loss` (1.5 % of equity at the open), working entries are cancelled and new entries are refused for the rest of the session. Positions keep their stops.
- **Drawdown.** Once the drawdown from peak equity passes `max_drawdown` (6 %), the kill switch engages. With `flatten_on_kill` every position is sold at market. The run continues but makes no entries until the switch is disarmed by command.
- **Kill switch by command.** Engaged and disarmed from the console or the API, recorded as an input event. Exits are never blocked by it.

Both loss checks pass at exactly the limit and act only beyond it. `limits.stress_gap` shows the market side: a day that opens about four sigma down with the regime forced to Stress ([05 §9](../05-mock-market.md#9-determinism-addressing-and-the-provider)).

**Try it yourself:** `limits.daily_loss` with `policy.max_daily_loss = 0.05`. The 12:00 entry that was refused with `daily_loss_limit` is approved, and a fourth decision follows at 15:50.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:limits.daily_loss begin -->
### `limits.daily_loss`

**The daily loss limit trips: working entries are cancelled and new entries refused for the rest of the session**

**Shows:** [docs/09-portfolio-and-risk.md#kill-switch-and-loss-limits](../09-portfolio-and-risk.md#kill-switch-and-loss-limits) · **Level:** run · **Case file:** `cases/limits/daily_loss.toml`

**Setup:** Symbol 3 is flat at $50.00 for an hour, then falls to $47.00 by 11:00; symbol 4 is flat at $40.00. At 10:00 100 shares of symbol 3 are bought (stop $49.00); at 10:10 a limit buy of 100 symbol 4 at $39.00 rests; at 12:00 a market buy of 50 symbol 4 is sent. max_daily_loss is 0.05 %.

![Scripted path of limits.daily_loss: price against minute of session, fills in red](../assets/cases/limits.daily_loss.svg)

```bash
artha case run limits.daily_loss    # the expectations, pass or fail, and the output hash
artha case run limits.daily_loss --dump trade --symbol 3    # the rows behind them, as JSON lines
artha case run limits.daily_loss --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → filled
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:10 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 0 10:10 — order 3 (entry) buy limit at 39 × 100: new → cancelled (limit: cancel working entries)
- day 0 10:10 — order 4 (stop_loss) sell stop at 38 × 100: held → cancelled (parent cancelled)
- day 0 10:10 — ledger `reserve`: reserved 3900; balances after: settled 95000, unsettled 0, reserved 3900
- day 0 10:36 — ledger `release`: reserved -3900; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:40 — fill of order 2 (stop_loss): sell × 100 at 49 (reference 49, slippage 0 bp, fees 0.1528); its bar 10:39–10:40: open 49.08, high 49.08, low 49, close 49, volume 11427
- day 0 10:40 — ledger `sell`: unsettled 4899.8472, settles on 2025-01-03; balances after: settled 95000, unsettled 4899.8472, reserved 0
- day 0 10:40 — trade closed by stop: 100 shares, entry 50, exit 49, net -100.1528, R -1.0015
- day 0 12:00 — risk decision 3 on a manual subject: rejected by `daily_loss_limit` (value 0.001, limit 0.0005)

**Every check of risk decision 3** (rejected, day 0 12:00, a manual subject), in the order the gate runs them:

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
| 10 | `price_below_min` | 40.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 50 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 2010.5025 | 95000 | pass |
| 16 | `bucket_envelope` | 2010.5025 | 9090.9091 | pass |
| 17 | `position_cap` | 2000.5 | 10000 | pass |
| 18 | `symbol_concentration` | 2000.5 | 9989.9847 | pass |
| 19 | `sector_cap` | 2000.5 | 29969.9542 | pass |
| 20 | `gross_exposure` | 2000.5 | 69929.893 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 50.5 | 1997.9969 | pass |
| 23 | `liquidity_cap` | 50 | 16455 | pass |
| 24 | `spread_wide` | 5 | 25 | pass |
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
| trade | `exit` = stop, `minute` = 70, `net` = -100.1528, `symbol` = 3 | `exit` = stop, `minute` = 70, `net` = -100.1528, `symbol` = 3 | pass | the stop-out on symbol 3 loses about 0.1 % of the day's starting equity |
| order | `order_kind` = limit, `reason` = limit: cancel working entries, `role` = entry, `statuses` = [new, cancelled], `symbol` = 4 | `order_kind` = limit, `reason` = limit: cancel working entries, `role` = entry, `statuses` = [new, cancelled], `symbol` = 4 | pass | the working limit entry on symbol 4 is cancelled when the block trips |
| decision | `approved` = false, `check.daily_loss_limit.limit` = 0.0005, `check.daily_loss_limit.value` = 0.001, `failed` = [daily_loss_limit], `minute` = 150, `subject_kind` = manual, `symbol` = 4 | `approved` = false, `check.daily_loss_limit.limit` = 0.0005, `check.daily_loss_limit.value` = 0.001, `failed` = [daily_loss_limit], `minute` = 150, `subject_kind` = manual, `symbol` = 4 | pass | a later entry is refused by DailyLossLimit |

**Why:** When -day_pnl exceeds max_daily_loss x equity at the open, working entries are cancelled and no entry is approved for the rest of the session; positions keep their stops.

<!-- case:limits.daily_loss end -->

<!-- case:limits.drawdown_halt begin -->
### `limits.drawdown_halt`

**A drawdown past max_drawdown engages the kill switch, which flattens every position**

**Shows:** [docs/09-portfolio-and-risk.md#kill-switch-and-loss-limits](../09-portfolio-and-risk.md#kill-switch-and-loss-limits) · **Level:** run · **Case file:** `cases/limits/drawdown_halt.toml`

**Setup:** Symbol 3 is flat at $50.00 for an hour, then falls to $47.00 by 11:00; symbol 4 is flat at $40.00. 100 shares of each are bought at 10:00 and 10:05 with stops far away ($45.00 and $38.00). max_drawdown is 0.2 %.

![Scripted path of limits.drawdown_halt: price against minute of session, fills in red](../assets/cases/limits.drawdown_halt.svg)

```bash
artha case run limits.drawdown_halt    # the expectations, pass or fail, and the output hash
artha case run limits.drawdown_halt --dump kill    # the rows behind them, as JSON lines
artha case run limits.drawdown_halt --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 45 × 100: held → new → cancelled (exit: Kill)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:05 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 0 10:05 — order 3 (entry) buy market × 100: new → filled
- day 0 10:05 — order 4 (stop_loss) sell stop at 38 × 100: held → new → cancelled (exit: Kill)
- day 0 10:05 — ledger `reserve`: reserved 4021.005; balances after: settled 95000, unsettled 0, reserved 4021.005
- day 0 10:06 — fill of order 3 (entry): buy × 100 at 40 (reference 40, slippage 0 bp, fees 0); its bar 10:05–10:06: open 40, high 40, low 40, close 40, volume 4767
- day 0 10:06 — ledger `release`: reserved -4021.005; balances after: settled 95000, unsettled 0, reserved 0
- day 0 10:06 — ledger `buy`: settled -4000; balances after: settled 91000, unsettled 0, reserved 0
- day 0 10:51 — risk decision 3 on a exit subject: approved, all 4 checks passed
- day 0 10:51 — risk decision 4 on a exit subject: approved, all 4 checks passed
- day 0 10:51 — order 5 (exit) sell market × 100: new → filled
- day 0 10:51 — order 6 (exit) sell market × 100: new → filled
- day 0 10:52 — fill of order 5 (exit): sell × 100 at 47.85 (reference 47.9, slippage 10.4384 bp, fees 0.1496); its bar 10:51–10:52: open 47.87, high 47.87, low 47.8, close 47.8, volume 6524
- day 0 10:52 — fill of order 6 (exit): sell × 100 at 40 (reference 40, slippage 0 bp, fees 0.1278); its bar 10:51–10:52: open 40, high 40, low 40, close 40, volume 5957
- day 0 10:52 — ledger `sell`: unsettled 4784.8504, settles on 2025-01-03; balances after: settled 91000, unsettled 4784.8504, reserved 0
- day 0 10:52 — ledger `sell`: unsettled 3999.8722, settles on 2025-01-03; balances after: settled 91000, unsettled 8784.7226, reserved 0
- day 0 10:52 — trade closed by kill: 100 shares, entry 50, exit 47.85, net -215.1496, R -0.4303
- day 0 10:52 — trade closed by kill: 100 shares, entry 40, exit 40, net -0.1278, R -0.0006

**Every check of risk decision 1** (approved, day 0 10:00, a manual subject), in the order the gate runs them:

| # | Check | Value | Limit | Result |
|---|---|---|---|---|
| 1 | `environment_refused` | 0 | 0 | pass |
| 2 | `kill_switch` | 0 | 0 | pass |
| 3 | `daily_loss_limit` | 0 | 0.015 | pass |
| 4 | `drawdown_limit` | 0 | 0.002 | pass |
| 5 | `stale_data` | 0 | 120 | pass |
| 6 | `halted` | 0 | 0 | pass |
| 7 | `outside_session` | 0 | 0 | pass |
| 8 | `bucket_closed` | 0 | 0 | pass |
| 9 | `side_not_allowed` | 0 | 0 | pass |
| 10 | `price_below_min` | 50.01 | 5 | pass |
| 11 | `pump_risk` | 0 | 60 | pass |
| 12 | `event_restricted` | 0 | 0 | pass |
| 13 | `zero_quantity` | 100 | 0 | pass |
| 14 | `invalid_stop` | 501 | 3 | pass |
| 15 | `insufficient_cash` | 5026.005 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 5001 | 30000 | pass |
| 20 | `gross_exposure` | 5001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 501 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| kill | `minute` = 81, `reason` = drawdown 0.21% reached the 0.20% limit | `minute` = 81, `reason` = drawdown 0.21% reached the 0.20% limit | pass | the kill switch engages when the drawdown passes 0.2 % |
| trade | `exit` = kill, `exit_px` = 47.85, `minute` = 82, `symbol` = 3 | `exit` = kill, `exit_px` = 47.85, `minute` = 82, `symbol` = 3 | pass | symbol 3, still falling, is exited at market with reason kill |
| trade | `exit` = kill, `exit_px` = 40, `minute` = 82, `symbol` = 4 | `exit` = kill, `exit_px` = 40, `minute` = 82, `symbol` = 4 | pass | symbol 4, flat, is exited too: flatten_on_kill sells every position |

**Why:** When (peak - equity) / peak exceeds max_drawdown the kill switch engages: working entries are cancelled and, with flatten_on_kill, every position is exited at market.

<!-- case:limits.drawdown_halt end -->

<!-- case:limits.kill_switch begin -->
### `limits.kill_switch`

**The kill switch by command: entries refused, exits allowed, then disarmed**

**Shows:** [docs/09-portfolio-and-risk.md#kill-switch-and-loss-limits](../09-portfolio-and-risk.md#kill-switch-and-loss-limits) · **Level:** run · **Case file:** `cases/limits/kill_switch.toml`

**Setup:** Symbols 3 and 4 are flat at $50.00 and $40.00. 100 symbol 4 are bought at 09:50; the kill switch is engaged by command at 10:00 (flatten_on_kill is false, so the position stays); a buy of symbol 3 is sent at 10:10; the switch is disarmed at 10:30 and the same buy is sent again at 10:40.

![Scripted path of limits.kill_switch: price against minute of session, fills in red](../assets/cases/limits.kill_switch.svg)

```bash
artha case run limits.kill_switch    # the expectations, pass or fail, and the output hash
artha case run limits.kill_switch --dump decision --symbol 3    # the rows behind them, as JSON lines
artha case run limits.kill_switch --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:50 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 09:50 — order 1 (entry) buy market × 100: new → filled
- day 0 09:50 — order 2 (stop_loss) sell stop at 39 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 09:50 — ledger `reserve`: reserved 4021.005; balances after: settled 100000, unsettled 0, reserved 4021.005
- day 0 09:51 — fill of order 1 (entry): buy × 100 at 40 (reference 40, slippage 0 bp, fees 0); its bar 09:50–09:51: open 40, high 40, low 40, close 40, volume 6932
- day 0 09:51 — ledger `release`: reserved -4021.005; balances after: settled 100000, unsettled 0, reserved 0
- day 0 09:51 — ledger `buy`: settled -4000; balances after: settled 96000, unsettled 0, reserved 0
- day 0 10:10 — risk decision 2 on a manual subject: rejected by `kill_switch` (value 1, limit 0)
- day 0 10:40 — risk decision 3 on a manual subject: approved, all 27 checks passed
- day 0 10:40 — order 3 (entry) buy market × 100: new → filled
- day 0 10:40 — order 4 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:40 — ledger `reserve`: reserved 5026.005; balances after: settled 96000, unsettled 0, reserved 5026.005
- day 0 10:41 — fill of order 3 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:40–10:41: open 50, high 50, low 50, close 50, volume 12035
- day 0 10:41 — ledger `release`: reserved -5026.005; balances after: settled 96000, unsettled 0, reserved 0
- day 0 10:41 — ledger `buy`: settled -5000; balances after: settled 91000, unsettled 0, reserved 0
- day 0 15:50 — risk decision 4 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — risk decision 5 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 5 (exit) sell market × 100: new → filled
- day 0 15:50 — order 6 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 5 (exit): sell × 100 at 50 (reference 50, slippage 0 bp, fees 0.1556); its bar 15:50–15:51: open 50, high 50, low 50, close 50, volume 16600
- day 0 15:51 — fill of order 6 (exit): sell × 100 at 40 (reference 40, slippage 0 bp, fees 0.1278); its bar 15:50–15:51: open 40, high 40, low 40, close 40, volume 9736
- day 0 15:51 — ledger `sell`: unsettled 4999.8444, settles on 2025-01-03; balances after: settled 91000, unsettled 4999.8444, reserved 0
- day 0 15:51 — ledger `sell`: unsettled 3999.8722, settles on 2025-01-03; balances after: settled 91000, unsettled 8999.7166, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50, exit 50, net -0.1556, R -0.0016
- day 0 15:51 — trade closed by session_end: 100 shares, entry 40, exit 40, net -0.1278, R -0.0013

**Every check of risk decision 2** (rejected, day 0 10:10, a manual subject), in the order the gate runs them:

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
| 15 | `insufficient_cash` | 5026.005 | 96000 | pass |
| 16 | `bucket_envelope` | 9026.005 | 22727.2727 | pass |
| 17 | `position_cap` | 5001 | 10000 | pass |
| 18 | `symbol_concentration` | 5001 | 10000 | pass |
| 19 | `sector_cap` | 9001 | 30000 | pass |
| 20 | `gross_exposure` | 9001 | 70000 | pass |
| 21 | `max_open_positions` | 2 | 8 | pass |
| 22 | `open_risk` | 201 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -340 | 0 | pass |

**Every check of risk decision 1** (approved, day 0 09:50, a manual subject), in the order the gate runs them:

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
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 4021.005 | 100000 | pass |
| 16 | `bucket_envelope` | 4021.005 | 22727.2727 | pass |
| 17 | `position_cap` | 4001 | 10000 | pass |
| 18 | `symbol_concentration` | 4001 | 10000 | pass |
| 19 | `sector_cap` | 4001 | 30000 | pass |
| 20 | `gross_exposure` | 4001 | 70000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 101 | 2000 | pass |
| 23 | `liquidity_cap` | 100 | 16455 | pass |
| 24 | `spread_wide` | 5 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -360 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `failed` = [kill_switch], `minute` = 40, `subject_kind` = manual, `symbol` = 3 | `approved` = false, `failed` = [kill_switch], `minute` = 40, `subject_kind` = manual, `symbol` = 3 | pass | while engaged an entry is refused by KillSwitch |
| position | `qty` = 100, `symbol` = 4 | `qty` = 100, `symbol` = 4 | pass | with flatten_on_kill = false the position on symbol 4 is kept |
| kill | `minute` = 30, `reason` = case | `minute` = 30, `reason` = case | pass | the switch is engaged at 10:00 |
| kill | `minute` = 60, `reason` = {absent: true} | `minute` = 60, `reason` = – | pass | and disarmed (armed again) at 10:30 |
| decision | `approved` = true, `minute` = 70, `subject_kind` = manual, `symbol` = 3 | `approved` = true, `minute` = 70, `subject_kind` = manual, `symbol` = 3 | pass | after the disarm the same entry is approved |
| decision | `approved` = true, `minute` = 380, `subject_kind` = exit, `symbol` = 4 | `approved` = true, `minute` = 380, `subject_kind` = exit, `symbol` = 4 | pass | the exit at flat_by passes the gate |

**Why:** An engaged kill switch fails the KillSwitch check of every entry. Exits are never blocked by it. Disarming by command restores entries.

<!-- case:limits.kill_switch end -->

<!-- case:limits.stress_gap begin -->
### `limits.stress_gap`

**A stress_gap day: the market opens about 4 sigma down and the regime is forced to Stress**

**Shows:** [docs/05-mock-market.md#9-determinism-addressing-and-the-provider](../05-mock-market.md#9-determinism-addressing-and-the-provider) · **Level:** run · **Case file:** `cases/limits/stress_gap.toml`

**Setup:** Seed 7, a 12-symbol universe, two sessions, the exercise preset with the default playbooks; a stress_gap script on the second session (offset 1).

```bash
artha case run limits.stress_gap    # the expectations, pass or fail, and the output hash
artha case run limits.stress_gap --dump truth --symbol 3    # the rows behind them, as JSON lines
artha case run limits.stress_gap --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0163 (>= 0.4: fail); intraday.vwap_dist_atr = 2.9197 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0833 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0022 (> 0: fail); 4 times, the last at day 1 11:20
- day 1 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0056 (>= 0.4: fail); intraday.vwap_dist_atr = 1.7159 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0084 (> 0: fail); 4 times, the last at day 1 11:25
- day 1 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0157 (>= 0.4: fail); intraday.vwap_dist_atr = 2.3967 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.16 (in [0.25, 0.6]: fail); 4 times, the last at day 1 11:10

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 1, `regime` = stress, `symbol` = 3 | `day_offset` = 1, `regime` = stress, `symbol` = 3 | pass | the truth regime of the gap day is stress |
| regime | `day_offset` = 1, `minute` = 5, `p` = {bear: 0.3356, bull: 0.4039, chop: 0.2463, stress: 0.0142}, `truth` = stress | `day_offset` = 1, `minute` = 5, `p` = {bear: 0.3356, bull: 0.4039, chop: 0.2463, stress: 0.0142}, `truth` = stress | pass | the regime posterior at the first scan of the gap day (09:35) against the truth label: the daily regime model has not yet seen the gap day, so Stress is still unlikely |
| summary | `abstentions` = [{code: no_setup, count: 155}], `day_offset` = 1, `equity` = 100000, `net_return` = 0 | `abstentions` = [{code: no_setup, count: 155}], `day_offset` = 1, `equity` = 100000, `net_return` = 0 | pass | the gap day's summary: no trade, no loss |

**Why:** The script forces a market gap of -4 sigma at the open and the Stress regime for the day. The risk gate and the kill switch are what such a day tests; positions are flat overnight under the Phase 1 policy, so the gap itself costs nothing.

<!-- case:limits.stress_gap end -->

