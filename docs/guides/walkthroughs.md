# Walkthroughs

Animated replays of ARTHA SIDDHI doing real work, and the architecture drawn as numbered flows. Each terminal panel types a command and prints its real output, and the step rail beside it ticks off what each command shows.

> [!IMPORTANT]
> Every result here comes from the **synthetic market**. A number on this page is a statement about the code and the generator, not evidence about any real market, and nothing here is investment advice.

How the terminals were made: the output was captured on 2026-12-21 from the release binary (`artha 0.1.0`) built from `phase-1` at commit 4f5796d, with a scratch `--data-dir` (left out of the commands, as in the [backtesting guide](backtesting.md)). `artha` is the release binary; from a clone, put `cargo run --release -p artha --` in front. Lines starting with `#` are narration, not output. Long tables are shortened where a narration line or `…` says so; every number shown is the real one. The `make null-market` lines come from the log of its run on 2026-12-20. Report and run ids differ on every machine.

> [!TIP]
> Each animation follows your system's *reduce motion* setting and shows its final frame instead. To read a terminal at full size, open the image on its own.

To change a walkthrough, edit [`docs/assets/flows/src/walkthroughs.py`](../assets/flows/src/walkthroughs.py) with newly captured output and run `make flows`; `make flows-check` fails while a committed SVG differs from its source. Never edit an SVG by hand.

## First run

Start the server on a free port, check its health, create a paper run on seed 2 with five sessions, play it unpaced and read its evaluation: five trades, three of them winners. The commands are those of [Getting started §3–4](getting-started.md#3-start-the-server-and-open-the-console); the JSON answers are trimmed with `jq`.

![Animated terminal: artha serve, curl health, POST /runs with seed 2, play the clock at speed 0, read the clock and the evaluation](../assets/flows/walkthrough-first-run.svg#gh-light-mode-only)
![Animated terminal: artha serve, curl health, POST /runs with seed 2, play the clock at speed 0, read the clock and the evaluation](../assets/flows/walkthrough-first-run.dark.svg#gh-dark-mode-only)

## A backtest across seeds

Three seeds of 20 sessions on 100 symbols with the exercise preset. The memory estimate comes first, then one row per seed and the spread across seeds. Every seed has fewer than 30 trades, so no expectancy is stated, and the notice says the exercise run tests the machinery, not a strategy. Reading the report is covered in [Backtesting §1](backtesting.md#1-one-run-and-reading-its-report) and the preset in [§4](backtesting.md#4-the-exercise-preset-testing-the-machinery-not-a-strategy).

![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.svg#gh-light-mode-only)
![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.dark.svg#gh-dark-mode-only)

## The case library

`artha case run fill.stop_gap` runs one scripted case: a stop gapped through after a halt fills at the reopening bar's open, about 4 % below the stop. Each expectation prints PASS or FAIL with the observed row, and the run's output hash must match the stored one. `artha case check --group fill` then runs all 14 fill cases. See [the worked examples](../examples/README.md) and [the fills page](../examples/fill.md).

![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.svg#gh-light-mode-only)
![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.dark.svg#gh-dark-mode-only)

## A sweep and a paired comparison

Two values of `policy.risk_per_trade` under one sweep id, then `artha compare` of the two reports, paired by seed. Both points count as trials. Seed 2 is identical in both, and the 90 % interval of the net-return difference spans zero: on three seeds the comparison says little, which is the point of showing it. See [Backtesting §5](backtesting.md#5-changing-one-thing---set-and-artha-compare) and [§6](backtesting.md#6-sweeps-and-why-every-configuration-counts-as-a-trial).

![Animated terminal: artha backtest with --sweep policy.risk_per_trade=0.0025,0.005, then artha compare of the two reports, paired by seed](../assets/flows/walkthrough-sweep.svg#gh-light-mode-only)
![Animated terminal: artha backtest with --sweep policy.risk_per_trade=0.0025,0.005, then artha compare of the two reports, paired by seed](../assets/flows/walkthrough-sweep.dark.svg#gh-dark-mode-only)

## The null-market check

`make null-market` runs the platform on a market with no directional term, where any measured edge would be a fault. Check 1 first requires enough trades and entered cases (the power floor), then asks each of C1–C3 to sit within three seed-clustered standard errors of its target; all three pass. Check 2 shows the default edge rule refusing nearly everything: 2 real plans in 600 seed-sessions. The rule is in [13 §5](../13-testing-and-gates.md#5-rules-that-prevent-self-deception) and the sized check with its first result in the [amendment](../plan/wp-44-45-after-acceptance.md#amendment-to-part-1-of-wp-44--the-size-of-the-null-market-check-architect-2026-12-20) and [finding 190](../plan/findings.md).

![Animated terminal: make null-market, the power floor, conditions C1 to C3 passing, and check 2 with 2 real plans](../assets/flows/walkthrough-null-market.svg#gh-light-mode-only)
![Animated terminal: make null-market, the power floor, conditions C1 to C3 passing, and check 2 with 2 real plans](../assets/flows/walkthrough-null-market.dark.svg#gh-dark-mode-only)

## Architecture flows

Each diagram plays its numbered flow: a packet travels each arrow in the order things happen, the destination pings, and the caption bar reads the step. The numbered legend under each diagram is the same story as text. They are generated from [`docs/assets/flows/src/concepts.py`](../assets/flows/src/concepts.py) by `make flows`.

### The system

The asynchronous shell (market provider, clock, SQLite store, REST and WebSocket, console) around the deterministic kernel: market events and commands go in, output events come out. See [02 §1](../02-architecture.md#1-shape).

![The system: the async shell around the deterministic kernel, with market events and commands in and output events out](../assets/flows/system-architecture.svg#gh-light-mode-only)
![The system: the async shell around the deterministic kernel, with market events and commands in and output events out](../assets/flows/system-architecture.dark.svg#gh-dark-mode-only)

### One minute close through the kernel

The pipeline stages of one `MinuteClose` step, in order, and what each passes to the next. See [02 §4](../02-architecture.md#4-pipeline-stages-and-their-cadence).

![One minute close through the kernel: the pipeline stages in order and what each passes on](../assets/flows/minute-close.svg#gh-light-mode-only)
![One minute close through the kernel: the pipeline stages in order and what each passes on](../assets/flows/minute-close.dark.svg#gh-dark-mode-only)

### A plan's life

From proposal through allocation, the risk gate, orders and fills to the ledger with T+1 settlement, the closed trade and its resolution, which feeds calibration (shadow plans included). See [09](../09-portfolio-and-risk.md) and [10](../10-paper-execution.md).

![A plan's life: proposal, allocation, risk gate, orders, fills, ledger, trade and resolution feeding calibration](../assets/flows/plan-life.svg#gh-light-mode-only)
![A plan's life: proposal, allocation, risk gate, orders, fills, ledger, trade and resolution feeding calibration](../assets/flows/plan-life.dark.svg#gh-dark-mode-only)

### Calibration's life cycle

Burn-in, the level correction, the Shrunk and Calibrated states and the playbook offsets. See [07 §7](../07-siddhi-inference.md#7-calibration).

![Calibration's life cycle: burn-in, level correction, Shrunk, Calibrated and playbook offsets](../assets/flows/calibration-life.svg#gh-light-mode-only)
![Calibration's life cycle: burn-in, level correction, Shrunk, Calibrated and playbook offsets](../assets/flows/calibration-life.dark.svg#gh-dark-mode-only)

### Paper and backtest: one kernel, two drivers

The paced paper driver and the unpaced backtest loop step the same kernel; only the driver, the pacing and what is stored differ. See [02 §5](../02-architecture.md#5-run-modes) and [11 §8](../11-evaluation-and-backtest.md#8-backtest).

![Paper and backtest: the same kernel stepped by a paced driver and by an unpaced loop](../assets/flows/paper-and-backtest.svg#gh-light-mode-only)
![Paper and backtest: the same kernel stepped by a paced driver and by an unpaced loop](../assets/flows/paper-and-backtest.dark.svg#gh-dark-mode-only)
