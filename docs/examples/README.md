# Worked examples: the case library

Every rule of the specification has a worked example here: a small scripted run of the real engine, the numbers that run produced, and the rule that makes those numbers what they are. Each example is also a test. If the engine stops behaving as the page says, `make cases` fails.

> [!NOTE]
> Every number on these pages comes from a run on the synthetic market of [05](../05-mock-market.md). The pages show how the code applies its rules. They say nothing about how any rule would do in a real market.

## What a case is

A case is one file, `cases/<group>/<name>.toml`, with four parts ([11 §10](../11-evaluation-and-backtest.md#10-the-case-library-wp-46a) gives the full format):

1. **A run.** A seed, a few sessions, a small universe, and usually a *script* that forces exactly one thing: a price path through given waypoints, a halt, a wide spread, a stale feed, a stress gap ([05 §9](../05-mock-market.md#9-determinism-addressing-and-the-provider)). Some cases also send commands at set minutes, such as a manual order, a cancel or the kill switch. A few cases have no script and follow a natural session found by a scan over development seeds. Each such case says so.
2. **Expectations.** Each one names a kind of output row (`fill`, `decision`, `plan`, `abstention`, `ledger`, …), the fields it must have, and a `note` naming the rule that requires them. A case never asserts something it merely happened to produce.
3. **An optional control run.** This is the same run with one change, such as a limit raised or an order sent earlier. The control shows the other side of the rule: the same plan approved, the same order filled.
4. **An explanation.** The setup in words, and why the outcome follows from the rule.

Beside each case file, `<name>.hash` stores the output hash of its runs. A change in behaviour therefore shows up even when every expectation still holds.

A few cases (6 of 160) are *unit* cases. In those, configuration and scripts cannot bring the kernel to the condition, for example a live environment, which the engine refuses before any run exists. A unit case calls a registered test function and prints its worked numbers instead of a run. Each one says why it cannot be a run.

## The pages

| Page | What it covers | Rules in |
|---|---|---|
| [Catalogue](catalogue.md) | Every case by group, with its rule, level and state, plus the 15 catalogue members that have no case and why | — |
| [playbook](playbook.md) | The six playbooks: target, stop, time stop, expiry, invalidation and each setup condition | [08 §4](../08-strategies-and-plans.md#4-playbooks) |
| [abstain](abstain.md) | One case per abstention code, with the evidence it carries | [08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) |
| [rules](rules.md) | The common rules: cool-down, stop distance, reward to risk | [08 §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal) |
| [shadow](shadow.md) | Shadow plans: made, resolved, superseded, capped | [08 §3.1](../08-strategies-and-plans.md#31-shadow-plans-and-burn-in) |
| [calibration](calibration.md) | Calibration maps over a run, the interval, playbook offsets | [07 §7.2](../07-siddhi-inference.md#72-map-for-ptarget) |
| [sizing](sizing.md) | Each sizing bound as the binding one | [09 §4.1](../09-portfolio-and-risk.md#41-size-of-one-plan) |
| [allocation](allocation.md) | Plans competing for cash, slots, risk and a bucket | [09 §4.2](../09-portfolio-and-risk.md#42-allocation-across-plans) |
| [risk](risk.md) | One rejection per risk check (27), each beside the same order approved | [09 §5](../09-portfolio-and-risk.md#5-risk-gate) |
| [fill](fill.md) | Every fill rule of the simulated broker | [10 §3](../10-paper-execution.md#3-fill-rules) |
| [order](order.md) | The order life cycle: brackets, expiry, cancel, time stop, flat by | [10 §2](../10-paper-execution.md#2-order-life-cycle) |
| [ledger](ledger.md) | Cash: reservations, fees, T+1 settlement, equity | [09 §2](../09-portfolio-and-risk.md#2-ledger) |
| [limits](limits.md) | Daily loss, drawdown, kill switch, stress gap | [09 §5](../09-portfolio-and-risk.md#kill-switch-and-loss-limits) |
| [market](market.md) | Day types and regimes against the truth label, faults, pumps, early close | [05](../05-mock-market.md), [07](../07-siddhi-inference.md) |
| [evaluation](evaluation.md) | Expectancy and its interval, n too small, deflated Sharpe, truth report, null market | [11](../11-evaluation-and-backtest.md) |
| [time](time.md) | No entries in the last minutes | [08 §2](../08-strategies-and-plans.md#2-time-buckets) |

## How to read one example

Each case block on a group page has the same parts, in this order:

- **The id and title**, the **Shows** link to the section of the specification that states the rule, the level (`run` or `unit`) and the case file.
- **Setup:** the script in words. When the case scripts a price path, a chart follows: price against minute of session (0 = 09:30, 390 = 16:00), with the fills of the case's symbol on that day as red dots.
- **The commands that reproduce it.** `artha case run <id>` reruns the case and prints each expectation with pass or fail. `--dump <kind>` prints the rows behind them as JSON lines. `--keep` stores the run so the console can open it.
- **What happens:** the main run, step by step, on the symbols the case names. Times are `day <n> HH:MM` (ET, day 0 = the first reported session). Each step is built from the run's own rows:
  - a **plan**: its entry kind and price, stop, target, R per share, P(target) with the calibration status, and the lower expected net R;
  - **sizing**: the quantity and each bound (risk, cash, position cap, liquidity, bucket), the Kelly scale and the binding bound;
  - an **abstention**: the code, the playbook and the conditions that failed. Repeats at later scans are counted on one line;
  - a **risk decision**: approved, or the failing checks with value and limit;
  - an **order**: its role, kind, price, quantity and status path (`held → new → filled`);
  - a **fill**: price, reference price, slippage in basis points, fees, and the bar it filled on (open, high, low, close, volume). That bar is the one that decided the price. Bar rows are timed by the minute they start, and fills are made at the step at the bar's close, so a fill stamped 10:01 was made on the bar 10:00–10:01;
  - a **ledger** entry: its kind, the change to settled, unsettled or reserved cash, and the balances after;
  - a **trade**: the exit reason, entry and exit prices, net result and R.
  At most 40 steps are printed. A longer run says how many more there are, and `--dump` shows them all.
- **Every check of a risk decision**: all 27 checks of the first rejected decision and of the first approved one, in the order the gate runs them, each with its value, limit and result. The gate runs every check every time ([09 §5](../09-portfolio-and-risk.md#5-risk-gate)), so the table shows the whole picture, not only the check that failed.
- **Expectations:** one row per expectation. *Expected* lists the fields the case requires. A field is an exact value (compared to 5 × 10⁻⁷), a range `{min, max}`, or a matcher such as `{absent: true}`. *Observed* lists the same fields read from the first matching row, so a failure shows what the run produced instead. When a case requires a number of rows other than "at least one", both columns end with `rows:`, giving the count required and the count matched. *Rule* is the expectation's note. Rows marked `(control)` are matched against the control run.
- **Why:** the rule with the case's numbers put in.
- **Try changing:** for a case with a control run, the edit that makes the control run and where its results are. Each group page also ends with a few edits that were run and checked when the pages were written.

## Running a case

From the command line, in the repository root:

```bash
artha case list --group fill            # the cases of a group
artha case run fill.stop_gap            # one case: every expectation, pass or fail, and the hash
artha case run fill.stop_gap --dump fill --symbol 3   # the fill rows of the run as JSON lines
artha case run risk.position_cap --dump decision --control   # the control run's decisions
artha case check                        # every case, in parallel; non-zero exit on any failure
make cases                              # the same, plus the catalogue and the stale-page check
```

Two of these, replayed from real output (one case with its expectations and stored hash, then the 14 cases of the fill group):

![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.svg#gh-light-mode-only)
![Animated terminal: artha case run fill.stop_gap with its two expectations and stored hash, then artha case check --group fill with 14 of 14 passing](../assets/flows/walkthrough-cases.dark.svg#gh-dark-mode-only)

Through the API, `POST /api/v1/cases/{id}/run` runs a case, stores its runs as paper runs with every event kept, and returns the expectation results. With `{"paused": true}` the main run becomes the active paper run, not yet stepped, so you can step through it in the console ([04 §8a](../04-api.md#8a-backtest-methods-and-the-case-library-wp-46a)). `artha case run <id> --keep` stores the runs from the command line so the console can open them. Lab's Examples tab, which runs and steps cases from the console, is the next part of this package (WP-46c, see [12](../12-frontend.md)).

## Changing a case to see what the rule does

`artha case run` also takes the path of a case file. To try a change without touching the library, copy the file outside `cases/`, add a `[control]` table with the change, and dump the control run:

```bash
cp cases/sizing/position_cap.toml ~/scratch/position_cap.toml
printf '\n[control]\nset = { "policy.max_position_frac" = 0.5 }\n' >> ~/scratch/position_cap.toml
artha case run ~/scratch/position_cap.toml --dump allocation --control
```

The main run's expectations still pass. The control run shows the plan sized with the bucket bound binding, at 264 shares instead of 195. The output-hash line reads `stored none`, because a copy has no stored hash. Any key that `artha backtest --set` takes works in `set` (`GET /config/keys` lists them).

## Adding a case

1. Write `cases/<group>/<name>.toml`. Start from a case of the same group. The id must be `<group>.<name>`, and `shows` must link to an existing heading (a test checks this).
2. State only what a rule requires, and give every expectation a `note` that names the rule. Use exact values only where the case scripts the path fully.
3. `artha case run <id>` until it passes, then `artha case bless <id>` to store its hash.
4. `make case-docs` to regenerate the pages (`artha case doc`). It rewrites only the text between a case's `<!-- case:<id> begin -->` and `<!-- case:<id> end -->` markers and appends a block for a new case. Prose outside the markers, such as each group page's introduction, is kept.
5. `make cases` must pass. It runs every case, checks the catalogue (every enum member has a case), and fails if a page or chart differs from what `artha case doc` would write now (`make case-docs-check`), or if a page or chart belongs to no case.

A case that cannot be made to pass because the platform is wrong is the most useful result there is: fix the platform. A case that cannot pass because the specification is unclear: record the reading in [contract-changes.md](../plan/contract-changes.md).

## Using a case for a bug report

A case is the smallest complete reproduction this platform has: seed, configuration, script and the rows that show the fault. To report a bug, copy the nearest case, change the script until it shows the fault, and write an expectation that states the rule being broken. Its `note` should name the section of the specification. Run it by path and attach the file with the output of `--dump`. See also [the backtesting guide](../guides/backtesting.md#11-the-case-library-and-bug-reports).
