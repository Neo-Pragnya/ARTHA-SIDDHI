# Cases: the ledger

The account is a cash account, and every movement of cash is a ledger entry that stores the resulting state, so the cash can be replayed from the deposit ([09 §2](../09-portfolio-and-risk.md#2-ledger)):

| Event | Entry | Effect |
|---|---|---|
| Run start | `deposit` | settled += starting cash |
| Entry approved | `reserve` | reserved += qty × reserve price + estimated fees |
| Buy fill | `release`, `buy` | the reservation for the filled quantity is released; settled −= qty × px |
| Fee on a fill | `fee` | settled −= fee (on a sell the fees are netted from the proceeds instead) |
| Entry cancelled or expired | `release` | the rest of the reservation is released |
| Sell fill | `sell` | unsettled += proceeds − fees, settling on the next trading day |
| Session open | `settle` | due proceeds move from unsettled to settled |

`available = settled − reserved`. A buy that needs more than that is refused, even when there is unsettled cash from a sale this morning (`unsettled_refused`). Equity is settled + unsettled + the value of the positions, and `equity_reconciliation` checks that identity through a day.

**Try it yourself:** every ledger line of a case is in its *What happens* list. `artha case run ledger.round_trip --dump ledger` prints them as rows with the balances after each one.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:ledger.equity_reconciliation begin -->
### `ledger.equity_reconciliation`

**Equity equals settled plus unsettled cash plus the value of the positions, through the day**

**Shows:** [docs/09-portfolio-and-risk.md#2-ledger](../09-portfolio-and-risk.md#2-ledger) · **Level:** run · **Case file:** `cases/ledger/equity_reconciliation.toml`

**Setup:** As fill.market: 100 shares of symbol 3 bought at 10:00 while the price rises to $53.00, sold at flat_by.

![Scripted path of ledger.equity_reconciliation: price against minute of session, fills in red](../assets/cases/ledger.equity_reconciliation.svg)

```bash
artha case run ledger.equity_reconciliation    # the expectations, pass or fail, and the output hash
artha case run ledger.equity_reconciliation --dump portfolio    # the rows behind them, as JSON lines
artha case run ledger.equity_reconciliation --keep    # store the run so the console can open it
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
| portfolio | `cash` = {reserved: 0, settled: 94997, unsettled: 0}, `equity` = 100147, `gross_exposure` = 5150, `minute` = 60, `unrealized` = 147 | `cash` = {reserved: 0, settled: 94997, unsettled: 0}, `equity` = 100147, `gross_exposure` = 5150, `minute` = 60, `unrealized` = 147 | pass | at 10:30, holding 100 shares: equity = settled + unsettled + 100 x last |
| portfolio | `cash` = {reserved: 0, settled: 94997, unsettled: 5299.8361}, `equity` = 100296.8361, `gross_exposure` = 0, `minute` = 390, `unrealized` = 0 | `cash` = {reserved: 0, settled: 94997, unsettled: 5299.8361}, `equity` = 100296.8361, `gross_exposure` = 0, `minute` = 390, `unrealized` = 0 | pass | at the close, flat: equity = cash |

**Why:** equity = settled + unsettled + sum of qty x last price; the portfolio snapshot states each part.

<!-- case:ledger.equity_reconciliation end -->

<!-- case:ledger.reserve_released begin -->
### `ledger.reserve_released`

**The cash reserved for a working entry is released when it is cancelled unfilled**

**Shows:** [docs/09-portfolio-and-risk.md#2-ledger](../09-portfolio-and-risk.md#2-ledger) · **Level:** run · **Case file:** `cases/ledger/reserve_released.toml`

**Setup:** Symbol 3 is flat at $50.00. A limit buy of 100 shares at $49.50 rests from 10:00 and never fills.

![Scripted path of ledger.reserve_released: price against minute of session, fills in red](../assets/cases/ledger.reserve_released.svg)

```bash
artha case run ledger.reserve_released    # the expectations, pass or fail, and the output hash
artha case run ledger.reserve_released --dump ledger    # the rows behind them, as JSON lines
artha case run ledger.reserve_released --keep    # store the run so the console can open it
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
| ledger | `after` = {reserved: 4950, settled: 100000, unsettled: 0}, `d_reserved` = 4950, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = reserve, `minute` = 30 | `after` = {reserved: 4950, settled: 100000, unsettled: 0}, `d_reserved` = 4950, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = reserve, `minute` = 30 | pass | the limit entry reserves qty x limit plus estimated fees |
| ledger | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = -4950, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = release, `minute` = 380, `order` = {absent: true} | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = -4950, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = release, `minute` = 380, `order` = – | pass | at flat_by the unfilled entry is cancelled and its whole reservation released |
| ledger | `ledger_kind` = buy, rows: 0 | `ledger_kind` = deposit, rows: 0 | pass | no buy |

**Why:** Reserved cash is not available to other orders. When the entry is cancelled, expired or rejected the remaining reservation is released.

<!-- case:ledger.reserve_released end -->

<!-- case:ledger.round_trip begin -->
### `ledger.round_trip`

**A round trip writes every ledger entry: deposit, reserve, release, buy, fee, sell**

**Shows:** [docs/09-portfolio-and-risk.md#2-ledger](../09-portfolio-and-risk.md#2-ledger) · **Level:** run · **Case file:** `cases/ledger/round_trip.toml`

**Setup:** As fill.market, with commission_per_share = $0.005 so that the buy also pays a fee: 100 shares of symbol 3 bought at 10:00 and sold at flat_by.

![Scripted path of ledger.round_trip: price against minute of session, fills in red](../assets/cases/ledger.round_trip.svg)

```bash
artha case run ledger.round_trip    # the expectations, pass or fail, and the output hash
artha case run ledger.round_trip --dump ledger    # the rows behind them, as JSON lines
artha case run ledger.round_trip --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.505; balances after: settled 100000, unsettled 0, reserved 5026.505
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50.03 (reference 50, slippage 6 bp, fees 0.5); its bar 10:00–10:01: open 50.01, high 50.05, low 50.01, close 50.05, volume 4634
- day 0 10:01 — ledger `release`: reserved -5026.505; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5003; balances after: settled 94997, unsettled 0, reserved 0
- day 0 10:01 — ledger `fee`: settled -0.5; balances after: settled 94996.5, unsettled 0, reserved 0
- day 0 15:50 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 3 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 3 (exit): sell × 100 at 53 (reference 53, slippage 0 bp, fees 0.6639); its bar 15:50–15:51: open 53, high 53, low 53, close 53, volume 16600
- day 0 15:51 — ledger `sell`: unsettled 5299.3361, settles on 2025-01-03; balances after: settled 94996.5, unsettled 5299.3361, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50.03, exit 53, net 295.8361, R 2.8722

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
| 15 | `insufficient_cash` | 5026.505 | 100000 | pass |
| 16 | `bucket_envelope` | 5026.505 | 22727.2727 | pass |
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
| ledger | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = 0, `d_settled` = 100000, `d_unsettled` = 0, `ledger_kind` = deposit, `minute` = -150 | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = 0, `d_settled` = 100000, `d_unsettled` = 0, `ledger_kind` = deposit, `minute` = -150 | pass | the run starts with a deposit of the starting cash into settled cash |
| ledger | `after` = {reserved: 5026.505, settled: 100000, unsettled: 0}, `d_reserved` = 5026.505, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = reserve, `minute` = 30 | `after` = {reserved: 5026.505, settled: 100000, unsettled: 0}, `d_reserved` = 5026.505, `d_settled` = 0, `d_unsettled` = 0, `ledger_kind` = reserve, `minute` = 30 | pass | the accepted entry reserves qty x ask x (1 + market_buffer) plus estimated fees |
| ledger | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = -5026.505, `d_settled` = 0, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = release, `minute` = 31 | `after` = {reserved: 0, settled: 100000, unsettled: 0}, `d_reserved` = -5026.505, `d_settled` = 0, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = release, `minute` = 31 | pass | the buy fill releases the reservation for the filled quantity |
| ledger | `after` = {reserved: 0, settled: 94997, unsettled: 0}, `d_reserved` = 0, `d_settled` = -5003, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = buy, `minute` = 31 | `after` = {reserved: 0, settled: 94997, unsettled: 0}, `d_reserved` = 0, `d_settled` = -5003, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = buy, `minute` = 31 | pass | the buy takes qty x px from settled cash |
| ledger | `after` = {reserved: 0, settled: 94996.5, unsettled: 0}, `d_reserved` = 0, `d_settled` = -0.5, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = fee, `minute` = 31 | `after` = {reserved: 0, settled: 94996.5, unsettled: 0}, `d_reserved` = 0, `d_settled` = -0.5, `d_unsettled` = 0, `fill` = 1, `ledger_kind` = fee, `minute` = 31 | pass | the commission on the buy is paid from settled cash (a Fee entry) |
| ledger | `after` = {reserved: 0, settled: 94996.5, unsettled: 5299.3361}, `d_reserved` = 0, `d_settled` = 0, `d_unsettled` = 5299.3361, `ledger_kind` = sell, `minute` = 381, `settles_on` = 2025-01-03 | `after` = {reserved: 0, settled: 94996.5, unsettled: 5299.3361}, `d_reserved` = 0, `d_settled` = 0, `d_unsettled` = 5299.3361, `ledger_kind` = sell, `minute` = 381, `settles_on` = 2025-01-03 | pass | the sell credits qty x px less fees to unsettled cash, due the next trading day |
| fill | `fees` = 0.6639, `px` = 53, `qty` = 100, `role` = exit, `symbol` = 3 | `fees` = 0.6639, `px` = 53, `qty` = 100, `role` = exit, `symbol` = 3 | pass | the sell's fees: commission, the regulatory fee on the notional and the per-share activity fee |

**Why:** Each entry stores the resulting cash state; replaying them from the deposit reproduces the state (an invariant checked every step).

<!-- case:ledger.round_trip end -->

<!-- case:ledger.t1_settlement begin -->
### `ledger.t1_settlement`

**Sale proceeds settle at the next session open**

**Shows:** [docs/09-portfolio-and-risk.md#2-ledger](../09-portfolio-and-risk.md#2-ledger) · **Level:** run · **Case file:** `cases/ledger/t1_settlement.toml`

**Setup:** As fill.market, over two sessions: the position bought at 10:00 is sold at flat_by on the first session.

![Scripted path of ledger.t1_settlement: price against minute of session, fills in red](../assets/cases/ledger.t1_settlement.svg)

```bash
artha case run ledger.t1_settlement    # the expectations, pass or fail, and the output hash
artha case run ledger.t1_settlement --dump ledger    # the rows behind them, as JSON lines
artha case run ledger.t1_settlement --keep    # store the run so the console can open it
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
- day 1 07:00 — ledger `settle`: settled 5299.8361, unsettled -5299.8361, settles on 2025-01-03; balances after: settled 100296.8361, unsettled 0, reserved 0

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
| ledger | `d_unsettled` = 5299.8361, `day_offset` = 0, `ledger_kind` = sell, `settles_on` = 2025-01-03 | `d_unsettled` = 5299.8361, `day_offset` = 0, `ledger_kind` = sell, `settles_on` = 2025-01-03 | pass | the sell on the first session is unsettled, due on the next trading day |
| ledger | `after` = {reserved: 0, settled: 100296.8361, unsettled: 0}, `d_settled` = 5299.8361, `d_unsettled` = -5299.8361, `day_offset` = 1, `ledger_kind` = settle, `minute` = -150 | `after` = {reserved: 0, settled: 100296.8361, unsettled: 0}, `d_settled` = 5299.8361, `d_unsettled` = -5299.8361, `day_offset` = 1, `ledger_kind` = settle, `minute` = -150 | pass | at the second session's open the amount moves from unsettled to settled |

**Why:** T+1: a sell is credited to unsettled cash with the next trading day as its settlement date; the Settle entry at that session's open moves it to settled cash.

<!-- case:ledger.t1_settlement end -->

<!-- case:ledger.unsettled_refused begin -->
### `ledger.unsettled_refused`

**A buy that would need unsettled cash is refused**

**Shows:** [docs/09-portfolio-and-risk.md#2-ledger](../09-portfolio-and-risk.md#2-ledger) · **Level:** run · **Case file:** `cases/ledger/unsettled_refused.toml`

**Setup:** A $10,000 account; symbol 3 is flat at $50.00. 180 shares are bought at 10:00 and closed at 10:10; a second buy of 180 shares is sent at 11:00, in the next bucket. The two buckets' weights and the position and exposure limits are raised so that only cash binds.

![Scripted path of ledger.unsettled_refused: price against minute of session, fills in red](../assets/cases/ledger.unsettled_refused.svg)

```bash
artha case run ledger.unsettled_refused    # the expectations, pass or fail, and the output hash
artha case run ledger.unsettled_refused --dump decision    # the rows behind them, as JSON lines
artha case run ledger.unsettled_refused --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 180: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 180: held → new → cancelled (exit: Manual)
- day 0 10:00 — ledger `reserve`: reserved 9046.809; balances after: settled 10000, unsettled 0, reserved 9046.809
- day 0 10:01 — fill of order 1 (entry): buy × 180 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — ledger `release`: reserved -9046.809; balances after: settled 10000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -9000; balances after: settled 1000, unsettled 0, reserved 0
- day 0 10:10 — risk decision 2 on a exit subject: approved, all 4 checks passed
- day 0 10:10 — order 3 (exit) sell market × 180: new → filled
- day 0 10:11 — fill of order 3 (exit): sell × 180 at 50 (reference 50, slippage 0 bp, fees 0.2801); its bar 10:10–10:11: open 50, high 50, low 50, close 50, volume 18338
- day 0 10:11 — ledger `sell`: unsettled 8999.7199, settles on 2025-01-03; balances after: settled 1000, unsettled 8999.7199, reserved 0
- day 0 10:11 — trade closed by manual: 180 shares, entry 50, exit 50, net -0.2801, R -0.0016
- day 0 11:00 — risk decision 3 on a manual subject: rejected by `insufficient_cash` (value 9046.809, limit 1000)

**Every check of risk decision 3** (rejected, day 0 11:00, a manual subject), in the order the gate runs them:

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
| 13 | `zero_quantity` | 180 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 9046.809 | 1000 | **fail** |
| 16 | `bucket_envelope` | 9046.809 | 90909.0909 | pass |
| 17 | `position_cap` | 9001.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9001.8 | 9999.7199 | pass |
| 19 | `sector_cap` | 9001.8 | 9999.7199 | pass |
| 20 | `gross_exposure` | 9001.8 | 9999.7199 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 181.8 | 9999.7199 | pass |
| 23 | `liquidity_cap` | 180 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -290 | 0 | pass |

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
| 13 | `zero_quantity` | 180 | 0 | pass |
| 14 | `invalid_stop` | 101 | 3 | pass |
| 15 | `insufficient_cash` | 9046.809 | 10000 | pass |
| 16 | `bucket_envelope` | 9046.809 | 90909.0909 | pass |
| 17 | `position_cap` | 9001.8 | 10000 | pass |
| 18 | `symbol_concentration` | 9001.8 | 10000 | pass |
| 19 | `sector_cap` | 9001.8 | 10000 | pass |
| 20 | `gross_exposure` | 9001.8 | 10000 | pass |
| 21 | `max_open_positions` | 1 | 8 | pass |
| 22 | `open_risk` | 181.8 | 10000 | pass |
| 23 | `liquidity_cap` | 180 | 49902 | pass |
| 24 | `spread_wide` | 4 | 25 | pass |
| 25 | `order_rate` | 0 | 30 | pass |
| 26 | `duplicate_intent` | 0 | 0 | pass |
| 27 | `overnight_not_allowed` | -350 | 0 | pass |

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| decision | `approved` = false, `check.insufficient_cash.limit` = 1000, `check.insufficient_cash.value` = 9046.809, `failed` = [insufficient_cash], `minute` = 90, `subject_kind` = manual | `approved` = false, `check.insufficient_cash.limit` = 1000, `check.insufficient_cash.value` = 9046.809, `failed` = [insufficient_cash], `minute` = 90, `subject_kind` = manual | pass | the second buy needs about $9,000 but settled cash less reservations is about $1,000: the proceeds of the first sale are unsettled |
| ledger | `after` = {reserved: 0, settled: 1000, unsettled: 8999.7199}, `d_unsettled` = 8999.7199, `ledger_kind` = sell, `settles_on` = 2025-01-03 | `after` = {reserved: 0, settled: 1000, unsettled: 8999.7199}, `d_unsettled` = 8999.7199, `ledger_kind` = sell, `settles_on` = 2025-01-03 | pass | the first sale's proceeds are unsettled until the next session |
| decision (control) | `approved` = true, `check.insufficient_cash.limit` = 1000, `check.insufficient_cash.value` = 502.6005, `minute` = 90, `subject_kind` = manual | `approved` = true, `check.insufficient_cash.limit` = 1000, `check.insufficient_cash.value` = 502.6005, `minute` = 90, `subject_kind` = manual | pass | a buy of 10 shares fits in the settled cash and is approved |

**Why:** Buys are paid from settled cash only (a cash account): after the round trip almost all of the account is unsettled until the next open, so InsufficientCash fails.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 180, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}, {command: {symbol: 3, type: close_position}, day_offset: 0, minute: 40}, {command: {kind: {type: market}, qty: 10, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 90}] (its `[control]` table). The rows marked (control) above are its results; `artha case run ledger.unsettled_refused --dump <kind> --control` prints its rows.

<!-- case:ledger.unsettled_refused end -->

