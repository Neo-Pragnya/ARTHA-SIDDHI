# Console tour

The console is the browser front end of ARTHA SIDDHI. It shows every step of the pipeline and the evidence behind it. This page walks through its eight screens. The design rules are in the [console specification](../12-frontend.md).

> [!NOTE]
> The screenshots show **fixture data**: a recorded sample served by the console's development fixture server (`npm run dev:fixtures` in `web/`), not the output of a real engine run. Numbers in them illustrate the layout only. Everything the console shows is on the synthetic market, and nothing in it is investment advice.

## The frame around every screen

- **Top bar**, left to right: the `SYNTHETIC · PAPER` badge (it reads `SYNTHETIC · BACKTEST`, and the console becomes read-only, when you view a stored run), the run id, play, step and skip controls, the speed, the virtual clock in New York time, the current bucket, equity, the day's result, drawdown, the **Kill** button (the kill switch: it cancels working entry orders, exits positions at market when `flatten_on_kill` is set, and blocks new entries until it is disarmed), the theme toggle and the command menu (`⌘K` or `Ctrl K`).
- **Rail** on the left: one item per screen. `g` followed by `d`, `p`, `f`, `o`, `e`, `l` or `s` jumps to Desk, Plans, Portfolio, Orders, Evaluation, Lab or Settings.
- **Status line** at the bottom: "Synthetic market · research only · not financial advice".
- Tables move with `j` and `k` (or the arrow keys) and open the selected row with `Enter`. `?` lists every shortcut.
- Adding `?run=<run_id>` to any address shows that stored run instead of the active paper run.

## Desk

![Desk screen: screener table on the left, a one-minute chart in the centre, the inspector with regime, patterns, volatility and plans on the right](../assets/console/desk-dark-1440.png)

Desk is the home screen and has three columns.

- **Screener** (left): the latest scan's candidates ranked by score, with last price, change, relative volume (RVOL), dollar volume, the top pattern and its probability, and a sparkline. `P` and `H` marks show a plan or a held position. Tabs switch to **Rejected** symbols (with their rejection codes) and **Held** symbols; chips filter by tag (gap up, high RVOL, squeeze, near high, catalyst).
- **Chart** (centre): candles for the selected symbol with session VWAP, EMA 9 and 20, the opening range, volume, and markers for plans and fills.
- **Inspector** (right): the market **regime** as a four-state probability bar; **patterns**, the day-type and episode hypotheses, each with its interval and calibration status; **volatility** forecasts; the **plans** for this symbol; and a manual paper order form at the bottom, which shows the risk gate's decision when it arrives.

## Symbol

![Symbol screen: a full-width chart with RSI, probability history and realised-variance pace panes, and tabs for features, plans, trades, catalysts and truth](../assets/console/symbol-dark-1440.png)

One symbol in depth. The chart switches between 1-minute, 5-minute, 15-minute and daily bars (`[` and `]` while the chart has focus) and has panes for RSI, the probability history of the top day-type hypothesis and the realised-variance pace. The tabs below hold the full feature set (with warm and fresh marks and a count of missing fields), the symbol's plans, trades and catalysts, and **Truth**: the hidden day type and episode next to what inference said, available only for sessions the clock has passed.

## Plans

![Plans screen: a table of every plan of the day with status filters, and the selected plan's trail from plan to trade in the inspector](../assets/console/plans-dark-1440.png)

Every plan of the day as a table, filtered by status along the pipeline: Proposed, Sized, Approved or Rejected, Working, Open, Closed or Expired. Each row shows the strategy, bucket, entry, stop, target, P(target) with its calibration status, the conservative expected result in R (`E[R] lo`), the quantity and the **binding** bound that set it.

Selecting a plan shows its **trail** in the inspector: the plan, the allocation, the risk decision (every check with its value against its limit, failed checks first), the orders, the fills and the trade result. The **Abstentions** tab lists the setups that were forming but did not become plans, with their codes, so that "why was nothing proposed?" has an answer.

## Portfolio

![Portfolio screen: cash split into settled, unsettled, reserved and available; exposure against limits; and the bucket table with envelopes and usage](../assets/console/portfolio-dark-1440.png)

- **Cash**: settled, unsettled (sale proceeds that settle next session), reserved (held for working entry orders) and available, with unsettled amounts listed by settle date.
- **Exposure and limits**: gross exposure, open risk, open positions, the day's loss and drawdown, each against its policy limit, and exposure by sector.
- **Buckets**: one row per time-of-day bucket with its window, weight, envelope, used, reserved, free, open risk and realised result. The current bucket is marked `NOW`; disabled buckets show why. The `ILLUSTRATIVE WEIGHTS` tag stays until the owner approves the weights.
- **Positions** further down the screen, with a Close action per row.

## Orders

![Orders screen: the order blotter with status tabs, and the selected order's details, bracket relations and fills with slippage](../assets/console/orders-dark-1440.png)

The blotter of every paper order: time, ticker, role (entry, stop loss, take profit), type, filled against total quantity, average price, status and parent plan. Selecting an order shows its details, its **relations** (an entry is the parent of a stop loss and a take profit, which cancel each other: one-cancels-other, OCO) and its **fills**, each with the reference price and the slippage in basis points. Working orders can be cancelled.

## Evaluation

![Evaluation screen: headline tiles, several reading "n too small", an equity curve with drawdown shading, daily results and the attribution table](../assets/console/evaluation-dark-1440.png)

Results of the run so far. Headline tiles show the net result, trades, win rate, expectancy in R, profit factor, maximum drawdown, Sharpe ratio and probabilistic Sharpe ratio. **A ratio needs at least 30 trades**; below that the tile reads "n too small" instead of a number, as most tiles do in the screenshot.

Below the tiles: the equity curve with drawdown shading, daily results, an attribution table by strategy, bucket, regime, thesis or exit reason, the calibration of P(target) (a reliability diagram and scores against a base-rate baseline), distributions of R, and abstention coverage. Every figure carries its sample size.

## Lab

![Lab screen: the runs table with mode, seed, label, status, sessions, configuration hash and result, and buttons for a new paper run, open, compare and delete](../assets/console/lab-dark-1440.png)

Runs, backtests and truth.

- **Runs**: every paper run and backtest seed with its mode, seed, label, status, sessions, configuration hash and headline result. Start a new paper run here, open one, tick two to compare them, or delete one that is not active.
- **Backtests**: start a multi-seed backtest and read its report: the spread of results across seeds, aggregated attribution and calibration, the deflated Sharpe ratio and the number of configurations tried.
- **Truth**: inference scored against the hidden labels for completed sessions: regime accuracy and log loss, the day-type confusion matrix, lead time.

The configuration hash identifies the exact resolved configuration of a run; results from different hashes are never merged.

## Settings

![Settings screen: the active run's identity and versions, the bucket table and the policy limits and execution costs, each against its default](../assets/console/settings-dark-1440.png)

A read-only view of the active run's configuration: run id, status, mode, seed, the versions of the policy, execution model, strategies, models and market, and the full configuration hash. Tabs show the policy (buckets, limits and gates, execution costs, each marked against its default), the strategies, the models and market, appearance (theme and row density) and the shortcut list. Strategy on/off switches are the only changes allowed here; they are sent to the engine as commands and recorded in the run.

## See also

- [Getting started](getting-started.md) to start a run that fills these screens.
- [Concepts](concepts.md) for what the numbers mean.
- [Console specification](../12-frontend.md) for the design system, keyboard map and accessibility rules.
