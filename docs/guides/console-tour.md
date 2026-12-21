# Console tour

The console is the browser front end of ARTHA SIDDHI. It shows every step of the pipeline and the evidence behind it. This page walks through its eight screens. The design rules are in the [console specification](../12-frontend.md).

> [!NOTE]
> The screenshots come from the real `artha` binary, not from fixtures. Most show a **synthetic exercise run**: seed 7, 200 symbols, 3 sessions after 5 burn-in sessions, the `exercise` preset (edge floor −1, fixed-fraction sizing), played unpaced. The Lab screenshot shows a 4-seed exercise backtest (3 sessions per seed); the sweep and the paired comparison use 4 seeds of 60 sessions, so that each seed has enough trades for a Sharpe ratio. An exercise run tests the machinery — orders, fills, the ledger, settlement — and its results say nothing about any strategy. The shadow-plan screenshot shows a default-configuration run with the same seed and burn-in. Everything the console shows is on the synthetic market, and nothing in it is investment advice. This page shows the console's dark theme; every screenshot also has a light twin from the same run (`docs/assets/console/<screen>-light-1440.png`), which the home page of the documentation site shows in its light theme.

## The frame around every screen

- **Top bar**, left to right: the `SYNTHETIC · PAPER` badge (it reads `SYNTHETIC · BACKTEST`, and the console becomes read-only, when you view a stored run), an `EXERCISE` badge while the run in view is an exercise run, the run id, play, step and skip controls, the speed, the virtual clock in New York time, the current bucket, equity, the day's result, drawdown, the **Kill** button (the kill switch: it cancels working entry orders, exits positions at market when `flatten_on_kill` is set, and blocks new entries until it is disarmed), the theme toggle and the command menu (`⌘K` or `Ctrl K`).
- **Rail** on the left: one item per screen. `g` followed by `d`, `p`, `f`, `o`, `e`, `l` or `s` jumps to Desk, Plans, Portfolio, Orders, Evaluation, Lab or Settings.
- **Status line** at the bottom: "Synthetic market · research only · not financial advice".
- Tables move with `j` and `k` (or the arrow keys) and open the selected row with `Enter`. `?` lists every shortcut.
- Adding `?run=<run_id>` to any address shows that stored run instead of the active paper run.

## Desk

![Desk screen: screener table on the left, a one-minute chart in the centre, the inspector with regime, patterns, volatility and plans on the right](../assets/console/desk-dark-1440.png)

Desk is the home screen and has three columns.

- **Screener** (left): the latest scan's candidates ranked by score, with last price, change, relative volume (RVOL), dollar volume, the top pattern and its probability, and a sparkline. `P` and `H` marks show a plan or a held position. Tabs switch to **Rejected** symbols (with their rejection codes) and **Held** symbols; chips filter by tag (gap up, high RVOL, squeeze, near high, catalyst).
- **Chart** (centre): candles for the selected symbol with session VWAP, EMA 9 and 20, the opening range, volume, and markers for plans and fills.
- **Inspector** (right): the market **regime** as a four-state probability bar (soft labels: a model posterior, not calibrated); **patterns**, the day-type and episode hypotheses, each with its interval and calibration status; **volatility** forecasts; the **plans** for this symbol; and a manual paper order form at the bottom, which shows the risk gate's decision when it arrives.

## Symbol

![Symbol screen: a full-width chart with RSI, probability history and realised-variance pace panes, and tabs for features, plans, trades, catalysts and truth](../assets/console/symbol-dark-1440.png)

One symbol in depth. The chart switches between 1-minute, 5-minute, 15-minute and daily bars (`[` and `]` while the chart has focus) and has panes for RSI, the probability history of the top day-type hypothesis and the realised-variance pace. The tabs below hold the full feature set (with warm and fresh marks and a count of missing fields), the symbol's plans, trades and catalysts, and **Truth**: the hidden day type and episode next to what inference said, available only for sessions the clock has passed.

## Plans

![Plans screen: a table of every plan of the day with status filters, and the selected plan's trail from plan to trade in the inspector](../assets/console/plans-dark-1440.png)

Every plan of the day (or of all sessions) as a table, filtered by status along the pipeline: Proposed, Sized, Approved or Rejected, Working, Open, Closed or Expired. Each row shows the strategy, bucket, entry, stop, target, P(target) with its calibration status, the conservative expected result in R (`E[R] lo`), the quantity and the **binding** bound that set it.

Selecting a plan shows its **trail** in the inspector: the plan, the allocation, the risk decision (every check with its value against its limit, failed checks first; a zero-quantity rejection names the bound that left nothing, such as "the order would be below the minimum notional"), the orders, the fills and the trade result. Its calibration facts show P(target) before and after calibration, the level correction and the playbook offset that moved it, and P(entry) when the run uses the entry-conditional outcome model. The **Abstentions** tab lists the setups that were forming but did not become plans, with their codes, so that "why was nothing proposed?" has an answer.

![Plans screen with the Shadow filter: four shadow plans marked in the table with their reason and resolution, and a shadow plan's trail without size or gate sections](../assets/console/plans-shadow-dark-1440.png)

The **Real / Shadow / All** filter above the status filter (Real by default) shows **shadow plans**: setups that were well formed but failed the edge rule (for example, costs exceed the edge) or a per-scan cap. They are never sized and never reach the risk gate; the engine follows each one as if one share had been bought and records how it resolved, for calibration. Shadow rows are marked, show their reason and resolution, and their trail has no size or gate sections. With today's uncalibrated defaults a default run proposes few or no real plans, so the shadow plans are where its setups show up. An abstention that produced a shadow plan links to it.

## Portfolio

![Portfolio screen: cash split into settled, unsettled, reserved and available; exposure against limits; and the bucket table with envelopes and usage](../assets/console/portfolio-dark-1440.png)

- **Cash**: settled, unsettled (sale proceeds that settle next session), reserved (held for working entry orders) and available, with unsettled amounts listed by settle date.
- **Exposure and limits**: gross exposure, open risk, open positions, the day's loss and drawdown, each against its policy limit, and exposure by sector.
- **Buckets**: one row per time-of-day bucket with its window, weight, envelope, used, reserved, free, open risk and realised result. The current bucket is marked `NOW`; disabled buckets show why. The `ILLUSTRATIVE WEIGHTS` tag stays until the owner approves the weights.
- **Positions** further down the screen, with a Close action per row.

## Orders

![Orders screen: the order blotter of an exercise run with status tabs, roles, fills against quantity, bracket relations, and the inspector waiting for a selection](../assets/console/orders-dark-1440.png)

The blotter of every paper order: time, ticker, role (entry, stop loss, take profit), type, filled against total quantity, average price, status and parent plan. Selecting an order shows its details, its **relations** (an entry is the parent of a stop loss and a take profit, which cancel each other: one-cancels-other, OCO) and its **fills**, each with the reference price and the slippage in basis points. Working orders can be cancelled.

## Evaluation

![Evaluation screen: headline tiles, several reading "n too small", an equity curve with drawdown shading, daily results and the attribution table](../assets/console/evaluation-dark-1440.png)

Results of the run so far, under the notice that every result here is about the code and the synthetic generator (for an exercise run a second, `EXERCISE` sentence says the run tests the machinery only). Headline tiles show the net result, trades, win rate, expectancy in R, profit factor, maximum drawdown, Sharpe ratio and probabilistic Sharpe ratio. **A ratio needs at least 30 trades**; below that the tile reads "n too small" instead of a number, as most tiles do in the screenshot.

Below the tiles: the equity curve with drawdown shading, daily results, an attribution table by strategy, bucket, regime, thesis or exit reason, the calibration of P(target) (the run's burn-in — "Burn-in: N sessions, M resolved cases" — and how the scored cases split between burn-in, shadow plans and real plans, then a reliability diagram and scores against a base-rate baseline), distributions of R, and abstention coverage. Every figure carries its sample size.

## Lab

![Lab screen: an exercise backtest report with the synthetic and exercise notice, the across-seed spread, results per seed and the start of the equity band across seeds](../assets/console/lab-dark-1440.png)

Runs, backtests, truth and examples. Long lists load 500 rows at a time: the table footer says how many rows are shown of how many (for example `Showing 500 of 1,234 (500 loaded)`), and **Load more** fetches the next 500. Filters and sorting apply to the loaded rows.

- **Runs**: every paper run and backtest seed with its mode, seed, label, status, sessions, configuration hash and headline result. Start a new paper run here (seed, sessions, cash, universe size, burn-in sessions, a preset — none or `exercise` — a market preset — default, standard, hard or null — and policy overrides), open one, tick two to compare them, or delete one that is not active.
- **Backtests**: start a multi-seed backtest and read its report. The form has the preset, the market preset, the burn-in sessions (empty means the server's default, shown greyed in the field), and overrides and sweeps (below). The report shows the spread of results across seeds, the equity band across seeds (median and 5–95 % per session, as a chart and a table), aggregated attribution and calibration, the deflated Sharpe ratio and the number of configurations tried. Choosing the **null** market preset shows a note: the null market has no edge by construction, so an edge reported there is a defect to find. Its report repeats this on a line marked `NULL`.
- **Truth**: inference scored against the hidden labels for completed sessions: regime accuracy and log loss, the day-type confusion matrix, lead time.
- **Examples**: the case library, described below.

### Overrides, sweeps and comparing two reports

![Lab sweep view: one row per grid point of target_r with trades, median net return, expectancy, Sharpe, deflated Sharpe, the trials each deflated Sharpe counts, and a link to each report](../assets/console/lab-sweep-dark-1440.png)

Under the backtest form, **Add override** sets one configuration key to a value (for example `strategies.orb_long.params.target_r` = `2.5`), and **Add sweep key** gives a key several comma-separated values. The key field suggests every settable key and shows its default. A misspelt key is refused with the nearest names, and the form shows the grid size as you type (at most 64 points). With a sweep, the button reads **Start sweep (N reports)**: one report per grid point.

The sweep view has one row per grid point, with its trades, median net return, expectancy, Sharpe, **deflated Sharpe** and **trials**. Every point of the grid, and every earlier configuration under the same label, counts as a trial, so the more you try, the more a good Sharpe is discounted. **Open** goes to that point's report.

![Paired comparison: the mean difference B − A per metric with a 90 % bootstrap interval and whether it excludes zero, then A, B and B − A for each seed](../assets/console/lab-pair-dark-1440.png)

**Compare two reports by seed** pairs two completed reports seed by seed. For net return, expectancy, maximum drawdown and trades it shows the mean difference B − A with a 90 % bootstrap interval, and whether that interval excludes zero. One table per metric lists every seed. Reports with different seeds cannot be paired: the view says why and offers **Compare unpaired**.

### Examples

![Lab Examples tab: cases grouped by group with a search field on the left; the selected case's setup, the script in words and the decisive moment, then the result of a run with each expectation met, its fields expected against observed, and the output hashes](../assets/console/lab-examples-dark-1440.png)

Every case of the case library, grouped, with a search over ids, titles, rules and covered members (`j`/`k` move between cases). A case page says which rule it shows (a link to that section of the documentation site, served by `make docs-serve`), its setup, the script in words with wall-clock times, and the **decisive moment**: when and on which symbol the thing the case shows happens.

- **Run** runs the case on the server and stores its run. Each expectation is marked **met** or **not met**, with the rows matched, and each field's expected and observed values side by side (a disagreeing field is marked "differs"). Below that come the output hashes against the stored ones, and links that open the stored run's Desk, Plans, Orders and Portfolio on the case's symbol.
- **Step through** makes the case the active paper run and steps the clock to just after the decisive moment, then opens the Desk on the case's symbol. Stop any active paper run first; unit cases have no run to step through.

![Desk after Step through: the global bar carries CASE · fill.stop_gap, the clock stands at 10:48 ET and the case's symbol is selected](../assets/console/desk-case-dark-1440.png)

While a case's run is in view, the global bar shows `CASE · <id>`, which links back to the case. The rail's Plans, Orders and Portfolio items then open filtered to the case's symbol.

The configuration hash identifies the exact resolved configuration of a run; results from different hashes are never merged.

## Settings

![Settings screen: the active run's identity and versions, the bucket table and the policy limits and execution costs, each against its default](../assets/console/settings-dark-1440.png)

A read-only view of the active run's configuration: run id, status, mode, seed, sessions and burn-in sessions, the exercise settings for an exercise run, the versions of the policy, execution model, strategies, models and market, and the full configuration hash. Tabs show the policy (buckets, limits and gates, execution costs, each marked against its default), the strategies, the models and market, appearance (theme and row density) and the shortcut list. Strategy on/off switches are the only changes allowed here; they are sent to the engine as commands and recorded in the run.

## See also

- [Getting started](getting-started.md) to start a run that fills these screens.
- [Concepts](concepts.md) for what the numbers mean.
- [Console specification](../12-frontend.md) for the design system, keyboard map and accessibility rules.
