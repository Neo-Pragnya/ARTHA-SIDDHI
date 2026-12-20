# Cases: evaluation

What a run's numbers mean, and how far to trust them ([11](../11-evaluation-and-backtest.md)):

- **Expectancy** is the mean net R per trade, with a 90 % stationary-bootstrap interval over *sessions*, because trades in one session share a market ([11 §4.1](../11-evaluation-and-backtest.md#41-interval-for-expectancy)). It is stated only from 30 trades and the interval only from 10 sessions. Below that the report says "n too small" and states nothing.
- **The deflated Sharpe ratio** discounts a good Sharpe ratio by the number of configurations tried. Every point of a sweep is a trial ([11 §4.3](../11-evaluation-and-backtest.md#43-deflated-sharpe-ratio)).
- **The truth report** scores inference against the generator's hidden labels after the session has closed ([11 §5](../11-evaluation-and-backtest.md#5-truth-report-synthetic-runs-only)).
- **The null market** keeps the volatility, regimes and day types of the standard market and removes every directional term. Nothing should find an edge there ([05 §4.1](../05-mock-market.md#41-drift-scale-and-the-null-market-wp-44-adr-017)).

`evaluation.expectancy_interval` scripts thirty trades with known results, so the expectancy can be checked by hand. Its control run stops one session short and shows the report refusing to state anything. The [backtesting guide](../guides/backtesting.md) shows the same measures on full multi-seed backtests.

> [!NOTE]
> Every number below comes from a run on the synthetic market. It shows how the code applies the rule, not how the rule would do in a real market.

<!-- case:evaluation.deflated_sharpe_sweep begin -->
### `evaluation.deflated_sharpe_sweep`

**The deflated Sharpe ratio falls as more configurations are tried**

**Shows:** [docs/11-evaluation-and-backtest.md](../11-evaluation-and-backtest.md) · **Level:** unit · **Case file:** `cases/evaluation/deflated_sharpe_sweep.toml`

**Why a unit case:** A sweep is many runs, and a case is one run; the deflated Sharpe ratio is computed by artha-eval over a report's seeds. The unit function evaluates it on a fixed series against more and more trials.

**Setup:** One series of 20 daily returns; trial Sharpe ratios spread between 0.5 and 1.5 times its own, for 1 to 32 trials.

```bash
artha case run evaluation.deflated_sharpe_sweep    # runs the unit function and prints its worked numbers
```
**Worked numbers:**

```json
[
  {
    "n_returns": 20,
    "psr_0": 0.999998604447834,
    "sharpe": 18.631118837378157,
    "step": "series"
  },
  {
    "deflated_sharpe": 0.999998604447834,
    "expected_max_sharpe": 0.0,
    "step": "1 trials",
    "trials": 1
  },
  {
    "deflated_sharpe": 1.3186264848305845e-19,
    "expected_max_sharpe": 3.4236779519370177,
    "step": "2 trials",
    "trials": 2
  },
  {
    "deflated_sharpe": 2.428059417692055e-94,
    "expected_max_sharpe": 6.326591033558175,
    "step": "4 trials",
    "trials": 4
  },
  {
    "deflated_sharpe": 1.7142685888947055e-179,
    "expected_max_sharpe": 8.323079758441812,
    "step": "8 trials",
    "trials": 8
  },
  {
    "deflated_sharpe": 3.559659969070885e-271,
    "expected_max_sharpe": 9.981478371264112,
    "step": "16 trials",
    "trials": 16
  },
  {
    "deflated_sharpe": 0.0,
    "expected_max_sharpe": 11.468914917489544,
    "step": "32 trials",
    "trials": 32
  }
]
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| unit (unit) | `psr_0` = 1, `sharpe` = 18.6311, `step` = series | `psr_0` = 1, `sharpe` = 18.6311, `step` = series | pass | the series' own Sharpe ratio and PSR(0) |
| unit (unit) | `deflated_sharpe` = 1, `expected_max_sharpe` = 0, `step` = 1 trials | `deflated_sharpe` = 1, `expected_max_sharpe` = 0, `step` = 1 trials | pass | against 1 trial(s) |
| unit (unit) | `deflated_sharpe` = 0, `expected_max_sharpe` = 3.4237, `step` = 2 trials | `deflated_sharpe` = 0, `expected_max_sharpe` = 3.4237, `step` = 2 trials | pass | against 2 trial(s) |
| unit (unit) | `deflated_sharpe` = 0, `expected_max_sharpe` = 6.3266, `step` = 4 trials | `deflated_sharpe` = 0, `expected_max_sharpe` = 6.3266, `step` = 4 trials | pass | against 4 trial(s) |
| unit (unit) | `deflated_sharpe` = 0, `expected_max_sharpe` = 8.3231, `step` = 8 trials | `deflated_sharpe` = 0, `expected_max_sharpe` = 8.3231, `step` = 8 trials | pass | against 8 trial(s) |
| unit (unit) | `deflated_sharpe` = 0, `expected_max_sharpe` = 9.9815, `step` = 16 trials | `deflated_sharpe` = 0, `expected_max_sharpe` = 9.9815, `step` = 16 trials | pass | against 16 trial(s) |
| unit (unit) | `deflated_sharpe` = 0, `expected_max_sharpe` = 11.4689, `step` = 32 trials | `deflated_sharpe` = 0, `expected_max_sharpe` = 11.4689, `step` = 32 trials | pass | against 32 trial(s) |

**Why:** DSR = PSR(SR0), SR0 the expected maximum Sharpe of N trials under the null: more trials raise SR0 and lower the probability that the result is real. A sweep counts every grid point as a trial (artha backtest --sweep), so the report's DSR falls as the grid grows.

<!-- case:evaluation.deflated_sharpe_sweep end -->

<!-- case:evaluation.expectancy_interval begin -->
### `evaluation.expectancy_interval`

**Expectancy in R and its bootstrap interval on a known set of 30 trades**

**Shows:** [docs/11-evaluation-and-backtest.md#41-interval-for-expectancy](../11-evaluation-and-backtest.md#41-interval-for-expectancy) · **Level:** run · **Case file:** `cases/evaluation/expectancy_interval.toml`

**Setup:** Seed 7, a 12-symbol universe, ten sessions, no playbooks. Each session symbols 3, 4 and 5 are flat at $50.00 until 10:00 and then move in a straight line to a set price at 15:50, cycling through +1.20, -0.60, +0.40, -0.90, +0.80 and +0.10 dollars; 100 shares of each are bought at 10:00 with the stop at $49.00 and held to flat_by. The control run stops after nine sessions.

![Scripted path of evaluation.expectancy_interval: price against minute of session, fills in red](../assets/cases/evaluation.expectancy_interval.svg)

```bash
artha case run evaluation.expectancy_interval    # the expectations, pass or fail, and the output hash
artha case run evaluation.expectancy_interval --dump trade    # the rows behind them, as JSON lines
artha case run evaluation.expectancy_interval --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:00 — risk decision 1 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — risk decision 2 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — risk decision 3 on a manual subject: approved, all 27 checks passed
- day 0 10:00 — order 1 (entry) buy market × 100: new → filled
- day 0 10:00 — order 2 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — order 3 (entry) buy market × 100: new → filled
- day 0 10:00 — order 4 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — order 5 (entry) buy market × 100: new → filled
- day 0 10:00 — order 6 (stop_loss) sell stop at 49 × 100: held → new → cancelled (exit: SessionEnd)
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 5026.005
- day 0 10:00 — ledger `reserve`: reserved 5026.005; balances after: settled 100000, unsettled 0, reserved 10052.01
- day 0 10:00 — ledger `reserve`: reserved 5028.015; balances after: settled 100000, unsettled 0, reserved 15080.025
- day 0 10:01 — fill of order 1 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4634
- day 0 10:01 — fill of order 3 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 9235
- day 0 10:01 — fill of order 5 (entry): buy × 100 at 50 (reference 50, slippage 0 bp, fees 0); its bar 10:00–10:01: open 50, high 50, low 50, close 50, volume 4121
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 100000, unsettled 0, reserved 10054.02
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 95000, unsettled 0, reserved 10054.02
- day 0 10:01 — ledger `release`: reserved -5026.005; balances after: settled 95000, unsettled 0, reserved 5028.015
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 90000, unsettled 0, reserved 5028.015
- day 0 10:01 — ledger `release`: reserved -5028.015; balances after: settled 90000, unsettled 0, reserved 0
- day 0 10:01 — ledger `buy`: settled -5000; balances after: settled 85000, unsettled 0, reserved 0
- day 0 15:50 — risk decision 4 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — risk decision 5 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — risk decision 6 on a exit subject: approved, all 4 checks passed
- day 0 15:50 — order 7 (exit) sell market × 100: new → filled
- day 0 15:50 — order 8 (exit) sell market × 100: new → filled
- day 0 15:50 — order 9 (exit) sell market × 100: new → filled
- day 0 15:51 — fill of order 7 (exit): sell × 100 at 51.2 (reference 51.2, slippage 0 bp, fees 0.1589); its bar 15:50–15:51: open 51.2, high 51.2, low 51.2, close 51.2, volume 16600
- day 0 15:51 — fill of order 8 (exit): sell × 100 at 49.4 (reference 49.4, slippage 0 bp, fees 0.1539); its bar 15:50–15:51: open 49.4, high 49.4, low 49.4, close 49.4, volume 9736
- day 0 15:51 — fill of order 9 (exit): sell × 100 at 50.4 (reference 50.4, slippage 0 bp, fees 0.1567); its bar 15:50–15:51: open 50.4, high 50.4, low 50.4, close 50.4, volume 5728
- day 0 15:51 — ledger `sell`: unsettled 5119.8411, settles on 2025-01-03; balances after: settled 85000, unsettled 5119.8411, reserved 0
- day 0 15:51 — ledger `sell`: unsettled 4939.8461, settles on 2025-01-03; balances after: settled 85000, unsettled 10059.6871, reserved 0
- day 0 15:51 — ledger `sell`: unsettled 5039.8433, settles on 2025-01-03; balances after: settled 85000, unsettled 15099.5304, reserved 0
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50, exit 51.2, net 119.8411, R 1.1984
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50, exit 49.4, net -60.1539, R -0.6015
- day 0 15:51 — trade closed by session_end: 100 shares, entry 50, exit 50.4, net 39.8433, R 0.3984
- day 1 07:00 — ledger `settle`: settled 5119.8411, unsettled -5119.8411, settles on 2025-01-03; balances after: settled 90119.8411, unsettled 9979.6894, reserved 0
- day 1 07:00 — ledger `settle`: settled 4939.8461, unsettled -4939.8461, settles on 2025-01-03; balances after: settled 95059.6871, unsettled 5039.8433, reserved 0
- day 1 07:00 — ledger `settle`: settled 5039.8433, unsettled -5039.8433, settles on 2025-01-03; balances after: settled 100099.5304, unsettled 0, reserved 0
- day 1 10:00 — risk decision 7 on a manual subject: approved, all 27 checks passed
- … and 347 more steps of the same kind (`--dump` prints every row).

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
| trade | rows: 30 | rows: 30 | pass | 30 trades, each closed at flat_by (15:50) |
| trade | `day_offset` = 0, `entry_px` = 50, `exit` = session_end, `exit_px` = 51.2, `fees` = 0.1589, `r` = 1.1984, `symbol` = 3 | `day_offset` = 0, `entry_px` = 50, `exit` = session_end, `exit_px` = 51.2, `fees` = 0.1589, `r` = 1.1984, `symbol` = 3 | pass | the first: bought at $50.00 with the stop at $49.00 (R = $1 a share), sold at $51.20: +1.2 R less fees |
| summary | `day_offset` = 9, `overall.expectancy_ci` = {hi: 0.1984, lo: 0.1318}, `overall.expectancy_r` = 0.1651, `overall.trades` = 30, `overall.win_rate` = 0.6667 | `day_offset` = 9, `overall.expectancy_ci` = {hi: 0.1984, lo: 0.1318}, `overall.expectancy_r` = 0.1651, `overall.trades` = 30, `overall.win_rate` = 0.6667 | pass | 30 trades over 10 sessions: the expectancy and its 90 % interval are stated |
| summary (control) | `day_offset` = 8, `overall.expectancy_ci` = {absent: true}, `overall.expectancy_r` = {absent: true}, `overall.trades` = 27 | `day_offset` = 8, `overall.expectancy_ci` = –, `overall.expectancy_r` = –, `overall.trades` = 27 | pass | the same trades over 9 sessions (27 trades): too few, nothing is stated |

**Why:** Expectancy is the mean net R per trade, here about (1.2 - 0.6 + 0.4 - 0.9 + 0.8 + 0.1) / 6 = 0.167 less fees. Its 90 % interval is a stationary bootstrap over sessions. Both are stated only from 30 trades and 10 sessions on ([11 §7](../11-evaluation-and-backtest.md)); below that the report states nothing.

**Try changing:** the control run is this case with `commands` = [{command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 0, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 0, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 0, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 1, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 1, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 1, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 2, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 2, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 2, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 3, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 3, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 3, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 4, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 4, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 4, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 5, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 5, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 5, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 6, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 6, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 6, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 7, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 7, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 7, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 3, type: manual_order}, day_offset: 8, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 4, type: manual_order}, day_offset: 8, minute: 30}, {command: {kind: {type: market}, qty: 100, side: buy, stop_px: 49, symbol: 5, type: manual_order}, day_offset: 8, minute: 30}], `market.scripts` = [{day_offset: 0, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 51.2], [390, 51.2]]}, {day_offset: 0, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 49.4], [390, 49.4]]}, {day_offset: 0, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.4], [390, 50.4]]}, {day_offset: 1, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 49.1], [390, 49.1]]}, {day_offset: 1, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 50.8], [390, 50.8]]}, {day_offset: 1, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.1], [390, 50.1]]}, {day_offset: 2, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 51.2], [390, 51.2]]}, {day_offset: 2, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 49.4], [390, 49.4]]}, {day_offset: 2, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.4], [390, 50.4]]}, {day_offset: 3, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 49.1], [390, 49.1]]}, {day_offset: 3, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 50.8], [390, 50.8]]}, {day_offset: 3, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.1], [390, 50.1]]}, {day_offset: 4, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 51.2], [390, 51.2]]}, {day_offset: 4, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 49.4], [390, 49.4]]}, {day_offset: 4, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.4], [390, 50.4]]}, {day_offset: 5, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 49.1], [390, 49.1]]}, {day_offset: 5, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 50.8], [390, 50.8]]}, {day_offset: 5, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.1], [390, 50.1]]}, {day_offset: 6, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 51.2], [390, 51.2]]}, {day_offset: 6, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 49.4], [390, 49.4]]}, {day_offset: 6, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.4], [390, 50.4]]}, {day_offset: 7, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 49.1], [390, 49.1]]}, {day_offset: 7, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 50.8], [390, 50.8]]}, {day_offset: 7, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.1], [390, 50.1]]}, {day_offset: 8, symbol: 3, type: path, waypoints: [[0, 50], [30, 50], [380, 51.2], [390, 51.2]]}, {day_offset: 8, symbol: 4, type: path, waypoints: [[0, 50], [30, 50], [380, 49.4], [390, 49.4]]}, {day_offset: 8, symbol: 5, type: path, waypoints: [[0, 50], [30, 50], [380, 50.4], [390, 50.4]]}], `sessions` = 9 (its `[control]` table). The rows marked (control) above are its results; `artha case run evaluation.expectancy_interval --dump <kind> --control` prints its rows.

<!-- case:evaluation.expectancy_interval end -->

<!-- case:evaluation.n_too_small begin -->
### `evaluation.n_too_small`

**Below 30 trades no expectancy is stated**

**Shows:** [docs/11-evaluation-and-backtest.md](../11-evaluation-and-backtest.md) · **Level:** run · **Case file:** `cases/evaluation/n_too_small.toml`

**Setup:** A natural run: seed 3, a 20-symbol universe, 1 session(s), the exercise preset with range_revert_long enabled (dev seed).

```bash
artha case run evaluation.n_too_small    # the expectations, pass or fail, and the output hash
artha case run evaluation.n_too_small --dump summary    # the rows behind them, as JSON lines
artha case run evaluation.n_too_small --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 09:45 — abstention `no_setup` of `orb_long` on symbol 14 — failed: day_type.p_trend_up = 0.0337 (>= 0.35: fail); day_type.p_spike_fade = 0.9511 (<= 0.35: fail)
- day 0 10:05 — abstention `no_setup` of `orb_long` on symbol 8 — failed: day_type.p_trend_up = 0.3295 (>= 0.35: fail); 2 times, the last at day 0 10:10
- day 0 10:15 — plan 1 `orb_long` (real): entry stop_limit 314.64, stop 313.28, target 315.74, R/share 0.82, P(target) 0.3594 (uncalibrated), E[R net, lo] -0.7216; final status expired
- day 0 10:15 — sizing of plan 1: qty 31 = the smallest of risk 250, cash 316, position cap 31, liquidity 69738, bucket 71 (Kelly scale 1); binding bound position_cap
- day 0 10:15 — abstention `no_setup` of `orb_long` on symbol 5 — failed: day_type.p_trend_up = 0.3283 (>= 0.35: fail)
- day 0 10:15 — risk decision 1 on a plan subject: approved, all 27 checks passed
- day 0 10:15 — order 1 (entry) buy stop_limit (stop 314.1, limit 314.19) × 31: new → expired (plan expiry)
- day 0 10:15 — order 2 (stop_loss) sell stop at 313.28 × 31: held → cancelled (parent expired)
- day 0 10:15 — order 3 (take_profit) sell limit at 315.74 × 31: held → cancelled (parent expired)
- day 0 10:15 — ledger `reserve`: reserved 9739.89; balances after: settled 100000, unsettled 0, reserved 9739.89
- day 0 10:20 — plan 2 `orb_long` (real): entry stop_limit 91.15, stop 90.69, target 91.5, R/share 0.27, P(target) 0.3403 (uncalibrated), E[R net, lo] -0.7826; final status expired
- day 0 10:20 — sizing of plan 2: qty 109 = the smallest of risk 740, cash 987, position cap 109, liquidity 50563, bucket 142 (Kelly scale 1); binding bound position_cap
- day 0 10:20 — risk decision 2 on a plan subject: approved, all 27 checks passed
- day 0 10:20 — order 4 (entry) buy stop_limit (stop 90.96, limit 90.99) × 109: new → expired (plan expiry)
- day 0 10:20 — order 5 (stop_loss) sell stop at 90.69 × 109: held → cancelled (parent expired)
- day 0 10:20 — order 6 (take_profit) sell limit at 91.5 × 109: held → cancelled (parent expired)
- day 0 10:20 — ledger `reserve`: reserved 9917.91; balances after: settled 100000, unsettled 0, reserved 19657.8
- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.ret_open_sigma = 0.6015 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 0.9488 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1263 (in [0.25, 0.6]: fail)
- day 0 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.337 (>= 0.4: fail); intraday.vwap_dist_atr = 3.3948 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.13 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0009 (> 0: fail); 4 times, the last at day 0 11:00
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 3 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.0606 (in [0, 0.8]: fail); 10 times, the last at day 0 11:25
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.0169 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 6 times, the last at day 0 11:25
- day 0 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.2451 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.145 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0002 (> 0: fail); 2 times, the last at day 0 14:55
- day 0 10:35 — ledger `release`: reserved -9739.89; balances after: settled 100000, unsettled 0, reserved 9917.91
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.7542 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1232 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0041 (> 0: fail); 4 times, the last at day 0 11:20
- day 0 10:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3688 (>= 0.4: fail); intraday.vwap_dist_atr = 3.9651 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0433 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:05
- day 0 10:40 — ledger `release`: reserved -9917.91; balances after: settled 100000, unsettled 0, reserved 0
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 18 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.8753 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0041 (in [0.25, 0.6]: fail); 7 times, the last at day 0 14:50
- day 0 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6109 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.8525 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 3 times, the last at day 0 11:25
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.lod_age_min = 16 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -3.0232 (in [0, 0.8]: fail)
- day 0 10:55 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -2.8538 (in [0, 0.8]: fail); 5 times, the last at day 0 11:15
- day 0 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 14 — failed: intraday.ret_open_sigma = 0.7807 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 1.4754 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2394 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0043 (> 0: fail)
- day 0 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6466 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.5996 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 11:20
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.ret_open_sigma = 0.6175 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.4262 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0588 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0007 (> 0: fail)
- day 0 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 8 — failed: intraday.ret_open_sigma = 0.6008 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.7142 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0559 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail)
- day 0 11:20 — abstention `no_setup` of `plunge_reclaim_long` on symbol 16 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 11:25
- day 0 11:25 — abstention `no_setup` of `plunge_reclaim_long` on symbol 11 — failed: intraday.lod_age_min = 17 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -6.1463 (in [0, 0.8]: fail)
- day 0 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 12 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 4.9618 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:35
- day 0 12:00 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: day_type.p_range = 0.4536 (>= 0.55: fail); intraday.adx_5m = 22.6916 (< 18: fail); intraday.range_pos = 0.2333 (<= 0.2: fail); plan.vwap_room_cost_multiple = 1.2996 (>= 4: fail); 2 times, the last at day 0 12:10
- day 0 12:05 — abstention `no_setup` of `range_revert_long` on symbol 1 — failed: day_type.p_range = 0.459 (>= 0.55: fail); intraday.adx_5m = 21.3637 (< 18: fail); plan.vwap_room_cost_multiple = 2.4193 (>= 4: fail)
- … and 134 more steps of the same kind (`--dump` prints every row).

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
| summary | `day_offset` = 0, `overall.expectancy_ci` = {absent: true}, `overall.expectancy_r` = {absent: true}, `overall.trades` = 3 | `day_offset` = 0, `overall.expectancy_ci` = –, `overall.expectancy_r` = –, `overall.trades` = 3 | pass | fewer than 30 trades: expectancy_r and its interval are null |

**Why:** With fewer than 30 trades the sample is too small to state an expectancy; the report says so rather than show a number.

<!-- case:evaluation.n_too_small end -->

<!-- case:evaluation.null_market begin -->
### `evaluation.null_market`

**The null market keeps the volatility, regimes and day types of the standard market and removes the direction**

**Shows:** [docs/05-mock-market.md#41-drift-scale-and-the-null-market-wp-44-adr-017](../05-mock-market.md#41-drift-scale-and-the-null-market-wp-44-adr-017) · **Level:** run · **Case file:** `cases/evaluation/null_market.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 1 session(s), the exercise preset and the default playbooks (dev seed). market_preset null (drift_scale 0); the control run uses the standard market.

```bash
artha case run evaluation.null_market    # the expectations, pass or fail, and the output hash
artha case run evaluation.null_market --dump truth --symbol 2    # the rows behind them, as JSON lines
artha case run evaluation.null_market --keep    # store the run so the console can open it
```

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth | `day_offset` = 0, `day_type` = range, `regime` = chop, `sigma_day` = 0.0191, `symbol` = 2 | `day_offset` = 0, `day_type` = range, `regime` = chop, `sigma_day` = 0.0191, `symbol` = 2 | pass | the truth draws of the null market |
| truth (control) | `day_offset` = 0, `day_type` = range, `regime` = chop, `sigma_day` = 0.0191, `symbol` = 2 | `day_offset` = 0, `day_type` = range, `regime` = chop, `sigma_day` = 0.0191, `symbol` = 2 | pass | are those of the standard market with the same seed |
| summary | `day_offset` = 0, `net_return` = 0.0026, `overall.trades` = 4 | `day_offset` = 0, `net_return` = 0.0026, `overall.trades` = 4 | pass | one session of the exercise preset on the null market |

**Why:** drift_scale = 0 removes every directional term and nothing else: the same regimes, day types and volatility, so no rule can have an edge. A single session proves nothing about edge; the null-market check of docs/13 runs many seeds (make null-market).

**Try changing:** the control run is this case with `market_preset` = standard (its `[control]` table). The rows marked (control) above are its results; `artha case run evaluation.null_market --dump <kind> --control` prints its rows.

<!-- case:evaluation.null_market end -->

<!-- case:evaluation.truth_report begin -->
### `evaluation.truth_report`

**The truth report: inference scored against the hidden labels**

**Shows:** [docs/11-evaluation-and-backtest.md](../11-evaluation-and-backtest.md) · **Level:** run · **Case file:** `cases/evaluation/truth_report.toml`

**Setup:** A natural run: seed 7, a 12-symbol universe, 3 session(s), the exercise preset and the default playbooks (dev seed).

```bash
artha case run evaluation.truth_report    # the expectations, pass or fail, and the output hash
artha case run evaluation.truth_report --dump truth_report    # the rows behind them, as JSON lines
artha case run evaluation.truth_report --keep    # store the run so the console can open it
```

**What happens** (main run):

- day 0 10:30 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -0.6338 (in [0, 0.8]: fail); 10 times, the last at day 0 11:25
- day 0 10:35 — abstention `no_setup` of `plunge_reclaim_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 1: fail); 2 times, the last at day 0 10:40
- day 0 10:45 — abstention `no_setup` of `plunge_reclaim_long` on symbol 1 — failed: intraday.lod_age_min = 15 (>= 20: fail); intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.5924 (in [0, 0.8]: fail)
- day 0 10:50 — abstention `no_setup` of `plunge_reclaim_long` on symbol 1 — failed: intraday.higher_lows = 0 (>= 1: fail); intraday.vwap_dist_atr = -1.6295 (in [0, 0.8]: fail); 8 times, the last at day 0 11:25
- day 0 14:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6373 (>= 0.8: fail); day_type.p_trend_up = 0.0009 (>= 0.4: fail); intraday.vwap_dist_atr = 7.5669 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0244 (in [0.25, 0.6]: fail); 5 times, the last at day 0 14:50
- day 0 14:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: day_type.p_trend_up = 0.0009 (>= 0.4: fail); intraday.vwap_dist_atr = 7.9982 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0192 (in [0.25, 0.6]: fail); 2 times, the last at day 0 14:55
- day 0 14:40 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6719 (>= 0.8: fail); day_type.p_trend_up = 0.0008 (>= 0.4: fail); intraday.vwap_dist_atr = 6.664 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1923 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0027 (> 0: fail)
- day 0 14:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6096 (>= 0.8: fail); day_type.p_trend_up = 0.0007 (>= 0.4: fail); intraday.vwap_dist_atr = 6.2093 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0012 (> 0: fail)
- day 0 14:50 — abstention `no_setup` of `range_break_long` on symbol 10 — failed: day_type.p_trend_up = 0.0008 (>= 0.35: fail); intraday.last_vs_high_30m_atr = -0.8671 (>= -0.3: fail)
- day 0 14:55 — abstention `no_setup` of `range_break_long` on symbol 10 — failed: intraday.range_30m_atr = 2.0705 (<= 2: fail); day_type.p_trend_up = 0.0009 (>= 0.35: fail)
- day 0 15:00 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.9017 (>= 1: fail); intraday.efficiency_30m = 0.2143 (>= 0.4: fail); day_type.p_trend_up = 0.001 (>= 0.5: fail); 3 times, the last at day 0 15:10
- day 0 15:10 — abstention `no_setup` of `power_hour_long` on symbol 11 — failed: intraday.ret_open_sigma = 0.8167 (>= 1: fail); day_type.p_trend_up = 0.3492 (>= 0.5: fail); 3 times, the last at day 0 15:20
- day 0 15:15 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: day_type.p_trend_up = 0.0012 (>= 0.5: fail)
- day 0 15:20 — abstention `no_setup` of `power_hour_long` on symbol 10 — failed: intraday.efficiency_30m = 0.3898 (>= 0.4: fail); day_type.p_trend_up = 0.0011 (>= 0.5: fail); 5 times, the last at day 0 15:40
- day 0 15:25 — abstention `no_setup` of `power_hour_long` on symbol 11 — failed: intraday.ret_open_sigma = 0.8602 (>= 1: fail); day_type.p_trend_up = 0.3484 (>= 0.5: fail); intraday.rvol_tod = 0.9987 (>= 1: fail)
- day 0 15:30 — abstention `no_setup` of `power_hour_long` on symbol 11 — failed: intraday.ret_open_sigma = 0.873 (>= 1: fail); intraday.efficiency_30m = 0.3137 (>= 0.4: fail); day_type.p_trend_up = 0.3498 (>= 0.5: fail)
- day 1 09:45 — abstention `no_setup` of `orb_long` on symbol 6 — failed: day_type.p_trend_up = 0.0013 (>= 0.35: fail); day_type.p_spike_fade = 0.9978 (<= 0.35: fail); intraday.gap_sigma = 3.1795 (<= 3: fail); 9 times, the last at day 1 10:25
- day 1 09:50 — abstention `no_setup` of `orb_long` on symbol 7 — failed: day_type.p_trend_up = 0.2265 (>= 0.35: fail); 8 times, the last at day 1 10:25
- day 1 10:00 — abstention `no_setup` of `orb_long` on symbol 4 — failed: intraday.rvol_tod = 1.2036 (>= 1.5: fail); day_type.p_trend_up = 0.2499 (>= 0.35: fail)
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 3.0775 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0313 (in [0.25, 0.6]: fail); intraday.ret_5m = 0 (> 0: fail); 3 times, the last at day 1 10:40
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 4 — failed: intraday.ret_open_sigma = 0.6319 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3671 (>= 0.4: fail); intraday.vwap_dist_atr = 3.5254 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1099 (in [0.25, 0.6]: fail); 2 times, the last at day 1 11:05
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0498 (>= 0.4: fail); intraday.vwap_dist_atr = 6.5559 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.046 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0006 (> 0: fail); 3 times, the last at day 1 10:40
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 4.2358 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0885 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0011 (> 0: fail); 5 times, the last at day 2 14:50
- day 1 10:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: intraday.ret_open_sigma = 0.7149 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3336 (>= 0.4: fail); intraday.vwap_dist_atr = 4.9867 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0 (in [0.25, 0.6]: fail); 4 times, the last at day 1 11:10
- day 1 10:35 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: intraday.ret_open_sigma = 0.6902 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3202 (>= 0.4: fail); intraday.vwap_dist_atr = 4.5411 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0741 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.0005 (> 0: fail); 6 times, the last at day 1 11:15
- day 1 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 2: fail); intraday.vwap_dist_atr = 2.5591 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0781 (in [0.25, 0.6]: fail); 2 times, the last at day 1 10:50
- day 1 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0684 (>= 0.4: fail); intraday.vwap_dist_atr = 4.5066 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1839 (in [0.25, 0.6]: fail)
- day 1 10:45 — abstention `no_setup` of `vwap_pullback_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 3.3071 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1871 (in [0.25, 0.6]: fail); 4 times, the last at day 2 14:55
- day 1 10:50 — abstention `no_setup` of `vwap_pullback_long` on symbol 5 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.0432 (>= 0.4: fail); intraday.vwap_dist_atr = 3.4714 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0038 (> 0: fail); 8 times, the last at day 1 11:25
- day 1 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3774 (>= 0.4: fail); intraday.vwap_dist_atr = 1.6041 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.2121 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.003 (> 0: fail)
- day 1 10:55 — abstention `no_setup` of `vwap_pullback_long` on symbol 6 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0 (>= 0.4: fail); intraday.vwap_dist_atr = 2.3976 (in [-0.3, 0.8]: fail); intraday.ret_5m = -0.0032 (> 0: fail); 7 times, the last at day 1 11:25
- day 1 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3906 (>= 0.4: fail); intraday.vwap_dist_atr = 1.8388 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.1818 (in [0.25, 0.6]: fail)
- day 1 11:00 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.6413 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2958 (>= 0.4: fail); intraday.vwap_dist_atr = 3.0054 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.0123 (in [0.25, 0.6]: fail); 3 times, the last at day 1 11:10
- day 1 11:05 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.7912 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3029 (>= 0.4: fail); intraday.ret_5m = -0.0033 (> 0: fail); 3 times, the last at day 1 11:20
- day 1 11:10 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.3087 (>= 0.4: fail); 2 times, the last at day 1 11:25
- day 1 11:15 — abstention `no_setup` of `vwap_pullback_long` on symbol 3 — failed: intraday.ret_open_sigma = 0.6362 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2785 (>= 0.4: fail); intraday.vwap_dist_atr = 2.7305 (in [-0.3, 0.8]: fail); intraday.pullback_depth = 0.125 (in [0.25, 0.6]: fail); intraday.ret_5m = -0.001 (> 0: fail); 3 times, the last at day 1 11:25
- day 1 11:25 — abstention `no_setup` of `vwap_pullback_long` on symbol 7 — failed: intraday.ret_open_sigma = 0.6409 (>= 0.8: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.2516 (>= 0.4: fail); intraday.vwap_dist_atr = 2.3363 (in [-0.3, 0.8]: fail)
- day 1 14:20 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6188 (>= 0.8: fail); intraday.above_vwap_frac = 0.6793 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.1586 (>= 0.4: fail); intraday.vwap_dist_atr = -1.736 (in [-0.3, 0.8]: fail); 2 times, the last at day 1 14:25
- day 1 14:30 — abstention `no_setup` of `vwap_pullback_long` on symbol 10 — failed: intraday.ret_open_sigma = 0.6668 (>= 0.8: fail); intraday.above_vwap_frac = 0.6567 (>= 0.7: fail); intraday.higher_lows = 0 (>= 2: fail); day_type.p_trend_up = 0.1603 (>= 0.4: fail); intraday.vwap_dist_atr = -1.4283 (in [-0.3, 0.8]: fail); intraday.ret_5m = 0 (> 0: fail); 2 times, the last at day 1 14:35
- day 2 10:05 — abstention `no_setup` of `orb_long` on symbol 10 — failed: intraday.rvol_tod = 1.4315 (>= 1.5: fail); day_type.p_trend_up = 0.1895 (>= 0.35: fail); 2 times, the last at day 2 10:25
- … and 29 more steps of the same kind (`--dump` prints every row).

**Expectations:**

| Kind | Expected | Observed | Result | Rule |
|---|---|---|---|---|
| truth_report | `day_type` = [{at: 10:00, log_loss: 0.9181, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.6364, top1_climatology: 0.5758}, {at: 11:00, log_loss: 0.821, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.697, top1_climatology: 0.5758}, {at: 13:00, log_loss: 0.6943, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.7879, top1_climatology: 0.5758}, {at: 15:00, log_loss: 0.593, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.8182, top1_climatology: 0.5758}], `episode_top1` = 0.1515, `labeller_accuracy` = 0.8485, `regime_accuracy` = 0, `regime_accuracy_climatology` = 1, `sessions` = 3, `vol_ratio` = 1.8829 | `day_type` = [{at: 10:00, log_loss: 0.9181, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.6364, top1_climatology: 0.5758}, {at: 11:00, log_loss: 0.821, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.697, top1_climatology: 0.5758}, {at: 13:00, log_loss: 0.6943, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.7879, top1_climatology: 0.5758}, {at: 15:00, log_loss: 0.593, log_loss_freq: 1.2475, log_loss_uniform: 1.6094, n: 33, top1: 0.8182, top1_climatology: 0.5758}], `episode_top1` = 0.1515, `labeller_accuracy` = 0.8485, `regime_accuracy` = 0, `regime_accuracy_climatology` = 1, `sessions` = 3, `vol_ratio` = 1.8829 | pass | the report of GET /runs/{id}/truth/report for this run |

**Why:** After each session the truth is revealed to the evaluation (never to the kernel): regime and day-type scores against climatology and uniform baselines, the labeller's accuracy, the volatility forecast's ratio and error.

<!-- case:evaluation.truth_report end -->

