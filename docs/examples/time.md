# Cases: time

The trading day is divided into buckets, which are capital envelopes by time of day ([08 §2](../08-strategies-and-plans.md#2-time-buckets)). Each bucket has its own playbooks, an envelope fixed at the open, and optionally an entry cut-off before its end. PowerHour (15:00–16:00) takes no entries after 15:40, and everything is flat by 15:50.

`time.last_minutes` sends the same manual buy at 15:42 and, in its control run, at 15:35: the first fails `bucket_closed`, the second is approved. Two other time rules have their cases elsewhere. The early-close session, where buckets ending after the close are cut at ten minutes before it, is `market.early_close`. A playbook outside its bucket records nothing at all: see `abstain.outside_bucket`.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:time.last_minutes begin -->
### `time.last_minutes`

**No entries in the last minutes of the session**

**Shows:** [docs/08-strategies-and-plans.md#2-time-buckets](../08-strategies-and-plans.md#2-time-buckets) · **Level:** run · **Case file:** `cases/time/last_minutes.toml`

**Setup:** Symbol 3 is flat at $50.00. A manual buy of 100 shares is sent at 15:42; the control run sends it at 15:35.

![Scripted path of time.last_minutes: price against minute of session, fills in red](../assets/cases/time.last_minutes.svg)

```bash
artha case run time.last_minutes    # the expectations, pass or fail, and the output hash
artha case run time.last_minutes --dump decision    # the rows behind them, as JSON lines
artha case run time.last_minutes --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 15:42 — risk decision 1 on a manual subject: rejected by `bucket_closed` (value 1, limit 0)

**Every check of risk decision 1** (rejected, day 0 15:42, a manual subject), in the order the gate runs them:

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
| 27 | `overnight_not_allowed` | -8 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `failed` = [bucket_closed], `minute` = 372, `subject_kind` = manual | `approved` = false, `failed` = [bucket_closed], `minute` = 372, `subject_kind` = manual | pass | at 15:42 the close bucket is past its entry cut-off (20 minutes before its end): BucketClosed |
| decision (control) | `approved` = true, `minute` = 365, `subject_kind` = manual | `approved` = true, `minute` = 365, `subject_kind` = manual | pass | at 15:35 the same order is approved |

**Why:** The PowerHour bucket (15:00-16:00) has entry_cutoff_min = 20: no entry after 15:40; positions are flat by 15:50.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 365}] (its `[control]` table). The rows marked (control) above are its results; `artha case run time.last_minutes --dump <kind> --control` prints its rows.

<!-- case:time.last_minutes end -->

