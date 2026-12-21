# Concepts

This page explains the ideas behind ARTHA SIDDHI in plain words. Each section ends with a link to the specification page that has the exact rules.

> [!IMPORTANT]
> Everything here runs on a synthetic market. Nothing in this project is investment advice, and no result measured on synthetic data says anything about profit in a real market.

## ARTHA and SIDDHI

The project has two halves with two names.

- **ARTHA** (Algorithmic Research, Trading and Hybrid Analytics) is the application: the synthetic market, the screener, the strategies, the portfolio and risk rules, the paper broker, evaluation, the API and the console.
- **SIDDHI** (Stochastic Inference for Dynamic Discovery and Heuristic Intelligence) is the reusable intelligence: features computed from bars, statistical models, pattern hypotheses and calibration.

The split is enforced in code. The `siddhi-*` crates depend only on `artha-core` (the shared types), never on the rest of ARTHA, so the intelligence can be reused elsewhere. Detail: [vision and scope](../01-vision-and-scope.md) and [architecture §2](../02-architecture.md#2-workspace).

## The pipeline

One Rust process runs a **kernel**: the part that makes every decision. The kernel is deterministic. It reads no clock, no file and no unseeded random source, so the same configuration and seed always produce the same run. Around it, an asynchronous **shell** feeds it market events, stores what it emits and serves the console.

Each time a minute bar closes, data moves through the stages below, always in the same order.

```mermaid
flowchart LR
    M[Market] --> F[Features]
    F --> S[Screener]
    S --> I[Inference]
    I --> T[Strategies]
    T --> A[Allocation]
    A --> R[Risk gate]
    R --> B[Paper broker]
    B --> E[Evaluation]
```

| Stage | What it does in plain words | Detail |
|---|---|---|
| Market | Produces minute bars, quotes, trading halts and news-like catalyst items for a universe of synthetic symbols. | [05](../05-mock-market.md) |
| Features | Turns completed bars into numbers per symbol: moving averages, VWAP, ATR, relative volume, realised volatility and so on. A feature only ever uses bars that have closed. | [06 §1–5](../06-features-and-screener.md) |
| Screener | Drops symbols that fail eligibility rules (too cheap, too illiquid, spread too wide, pump-pattern risk) and ranks the rest by a score. The top 20 become candidates; every rejection keeps its reason. | [06 §6](../06-features-and-screener.md#6-screener) |
| Inference | For each candidate, estimates volatility, the market regime, the most likely shape of today (the day type), the multi-day episode, and the probability that a given trade plan reaches its target before its stop. Every probability comes with an interval and a calibration status. | [07](../07-siddhi-inference.md) |
| Strategies | Six playbooks (five enabled by default) read the features and inference and either propose a **plan** (entry, stop, target, expiry, evidence) or **abstain** with a reason. | [08](../08-strategies-and-plans.md) |
| Allocation | Sizes each plan: how many shares the risk budget, the cash, the position cap, liquidity and the time-of-day bucket allow. The smallest of these wins and is named as the *binding* bound. | [09 §4](../09-portfolio-and-risk.md#4-sizing-and-allocation) |
| Risk gate | Runs 27 deterministic checks on every sized plan and every manual order (loss limits, stale data, halts, caps, spread, order rate and more). All checks run every time, and an order is created only if every one passes. No model output can place an order without passing the gate. | [09 §5](../09-portfolio-and-risk.md#5-risk-gate) |
| Paper broker | A built-in broker simulator fills approved orders against later bars with conservative rules: spread, market impact, partial fills, halts and fees. An order created at one minute can fill no earlier than the next bar. | [10](../10-paper-execution.md) |
| Evaluation | Measures closed trades and the whole run: results in R, drawdown, calibration of the stated probabilities, and honesty checks such as the deflated Sharpe ratio. | [11](../11-evaluation-and-backtest.md) |

The ledger (cash and positions) sits between the broker and the next allocation, so the portfolio a plan is sized against always reflects the fills so far. The full stage table, with the cadence of each stage, is in [architecture §4](../02-architecture.md#4-pipeline-stages-and-their-cadence).

The same pipeline seen from one plan's point of view.

![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](../assets/flows/plan-life.svg#gh-light-mode-only)
![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](../assets/flows/plan-life.dark.svg#gh-dark-mode-only)

## Run modes

A **run** is one isolated execution of the engine with its own seed, configuration, ledger and results.

- A **paper run** is paced by a virtual clock you control from the console: play, pause, step, and speeds from 1× to 600×. One paper run can be active at a time.
- A **backtest** runs the same kernel headless and unpaced over many seeds, and stores a report.

Both use the same code path. A paper run played at 600× and the same run stepped minute by minute produce identical output. Live trading is not part of Phase 1, and the engine refuses a live environment.

## What "synthetic" means

The market in Phase 1 is generated on your machine from a seed by the `artha-market` crate. It is built to make the pipeline work hard: fat tails, volatility that clusters, intraday seasonality, sectors that move together, trends that start and stop, overnight gaps, halts and catalyst items.

The generator drives prices from hidden states at three time scales:

1. a **market regime** per day: Bull, Chop, Bear or Stress;
2. a multi-day **episode** per symbol: Neutral, Rally, Selloff, BlowOff, Bottom or Consolidation;
3. a **day type** per symbol and day: SpikeFade, TrendUp, PlungeRecover, TrendDown or Range.

Because these states are generated, their true values are known. They are written out as **truth labels**.

### Why truth labels are hidden

The truth labels never enter the kernel. Inference has to estimate the regime, episode and day type from prices and volumes alone, exactly as it would have to on a real market. After a session has passed, evaluation compares what inference said with the truth and produces a **truth report**: regime accuracy, day-type log loss, how many minutes inference needed to become confident. That is how the project checks that inference carries information and that the code recovers what the generator put in.

The console shows truth only for sessions the clock has already passed. Revealing it earlier in a paper run is possible but marks the run as `truth_revealed`.

### What synthetic results cannot tell you

A good score on the synthetic market shows that the pipeline is wired correctly and that the estimators work on data shaped like their assumptions. It does not show that anything works on a real market. Real spreads, queues, news and crowd behaviour are not modelled, and the classifier and the generator share a vocabulary of shapes. Detail: [05 §13](../05-mock-market.md#13-what-this-market-cannot-tell-you).

## Probabilities and calibration

SIDDHI reports a probability as three numbers and a label: the value, a low and high bound, and a **calibration status**. A probability is "calibrated" when, over many cases where it said 40%, about 40% came true.

| Status | When | What the probability is |
|---|---|---|
| `Uncalibrated` | fewer than 20 resolved cases | the model's raw number, with a wide interval of ±0.15 |
| `Shrunk` | 20 or more, but fewer than 100 (`cal_full_cases`) | a blend of the calibrated value and the overall frequency, weighted by how many cases exist, with a widened interval |
| `Calibrated` | 100 or more | the value from the calibration map, with a 90% Wilson interval |

The calibration map is fitted at each session open from cases resolved *before* that session, then frozen for the session. It never uses the cases it is about to score. The console shows the status beside every probability (for example `0.42 ±0.07 · shrunk n=64`).

### Shadow resolution

To learn, calibration needs to know how every plan would have ended, not only the plans that were funded. A **shadow tracker** follows each proposed plan with the same fill rules for one share, and records whether it reached its target, hit its stop, timed out or never entered. Detail: [10 §6](../10-paper-execution.md#6-shadow-resolution) and [07 §7](../07-siddhi-inference.md#7-calibration).

### Calibration and why a new run may not trade

A plan is proposed only if its estimated edge after costs, computed from the *low* end of the probability interval, clears a threshold. A fresh run has no resolved cases, so its probabilities are uncalibrated and their intervals are wide, and few or no plans clear the threshold. In early engine runs nothing traded at all for this reason.

Two mechanisms ([WP-32](../plan/wp-32-33-follow-ups.md)) address this:

- **Shadow plans.** A well-formed setup that fails only the edge rule or the per-scan cap is still tracked as a shadow plan. It is never sized, gated or turned into an order, but its outcome enters the calibration set.
- **Burn-in sessions.** A run starts with a number of sessions (20 by default; `burn_in_sessions` in `POST /runs`, `--burn-in-sessions` for `artha backtest`) that only learn: the pipeline runs, shadow plans resolve, calibration maps are fitted, but nothing is allocated, gated or filled and equity stays at the starting cash. Burn-in sessions come strictly before the reported sessions, so this is not look-ahead.

They give calibration cases, but they do not make a run trade: in the [WP-32 measurement](../plan/reports/wp-32.md) (200 symbols, 5 seeds of 60 sessions, default settings) runs averaged 0.23 trades per reported session, and 15 % of sessions had a trade. The `exercise` preset (`"preset": "exercise"`, `artha serve --preset exercise`, `artha backtest --preset exercise`) lowers the edge threshold to −1 R, turns Kelly sizing off and risks a fixed 0.25 % per trade, so that orders, fills and the ledger can be exercised even when calibration concludes there is no edge. Results of such a run say nothing about a strategy, and every report of one says so.

How shadow plans feed calibration.

![Animated flow of calibration: burn-in and resolved cases move a probability from uncalibrated to shrunk to calibrated, with playbook offsets, before P(target) is used for the edge rule and sizing](../assets/flows/calibration-life.svg#gh-light-mode-only)
![Animated flow of calibration: burn-in and resolved cases move a probability from uncalibrated to shrunk to calibrated, with playbook offsets, before P(target) is used for the edge rule and sizing](../assets/flows/calibration-life.dark.svg#gh-dark-mode-only)

## Abstentions

When a playbook's setup was forming but something specific stopped it, the strategy **abstains** and records a code and its evidence. An abstention is a valid, recorded result, not an error. It answers the question "why was nothing proposed?".

| Code | Meaning |
|---|---|
| `NotWarm` | not enough history yet for the features or models involved |
| `StaleData` | the latest data is too old to act on |
| `Halted` | the symbol is halted |
| `LowConfidence` | the inference was not confident enough, or the plan lost out to better ones under the per-scan cap |
| `NoSetup` | the setup did not complete: stop distance or reward to risk failed |
| `NegativeEdge` | the expected result in R is below the threshold even before costs |
| `CostsExceedEdge` | there was an edge before costs, but not after |
| `OutsideBucket` | the strategy does not trade in the current time-of-day bucket |
| `RegimeBlocked` | the probability of a Stress regime is 0.5 or more |

If a setup was not forming at all, the strategy simply skips and nothing is recorded, so the abstention list stays meaningful. Detail: [08 §1 and §3](../08-strategies-and-plans.md#3-common-rules-applied-by-the-kernel-to-every-proposal).

## Buckets and capital

The trading day is split into **buckets**, windows of time that each get a share of equity at the session open: Premarket, Open, LateMorning, Midday, Observation, Afternoon, PowerHour and Overnight. Premarket and Overnight are disabled in Phase 1, Observation allows no new entries, and everything is flat by 15:50 ET. The weights are marked *illustrative* until the owner approves them. A disabled bucket's capital stays in cash. Detail: [08 §2](../08-strategies-and-plans.md#2-time-buckets).

The account is a cash account: long only, no leverage, and sale proceeds settle on the next session (T+1), so a bucket does not refill during the day. Detail: [09 §1–3](../09-portfolio-and-risk.md#1-account-model).

## Where to go next

- [Console tour](console-tour.md) shows where each of these concepts appears on screen.
- [Glossary](glossary.md) defines the remaining terms.
- [Testing and gates](../13-testing-and-gates.md) lists the rules that keep results honest.
