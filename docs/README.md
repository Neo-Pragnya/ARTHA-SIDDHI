# ARTHA SIDDHI — specification

New to the project? Start with the guides:

| Guide | Read it for |
|---|---|
| [Getting started](guides/getting-started.md) | Prerequisites, build, starting the console, a paper run, a backtest, where output goes |
| [Concepts](guides/concepts.md) | The pipeline in plain words, ARTHA and SIDDHI, synthetic data and truth labels, calibration, abstentions |
| [Console tour](guides/console-tour.md) | One section per console screen, with screenshots |
| [Configuration](guides/configuration.md) | The files in `config/` and what their main settings do |
| [Backtesting](guides/backtesting.md) | The backtest methods, each with a real command and its output: many seeds, the three markets, `--set` and `artha compare`, sweeps and the deflated Sharpe ratio, ablations, walk-forward, stress scripts, exact reproduction, keep-events and timing |
| [Debugging](guides/debugging.md) | Where data and logs are, reproducing a run, following a plan through the API, debug logging and stage timing, tests, an "if you see X" table |
| [Glossary](guides/glossary.md) | Terms used across the console, the reports and this specification |

**Worked examples.** [docs/examples](examples/README.md) has one worked example per rule: 160 small scripted runs of the real engine, each with the numbers that run produced, the rule that explains them and the command that reproduces it, grouped by topic (playbooks, abstentions, sizing, the risk gate, fills, the ledger and more). The [catalogue](examples/catalogue.md) lists them all. Each example is also a test (`make cases`).

The specification below is the authority. Read it in order the first time; afterwards each page stands alone.

| # | Page | Read it for |
|---|---|---|
| 01 | [Vision and scope](01-vision-and-scope.md) | What Phase 1 is, what it leaves out, the decisions, the principles |
| 02 | [Architecture](02-architecture.md) | The deterministic kernel, the workspace, run modes, budgets |
| 03 | [Contracts](03-contracts.md) | The shared types, events and storage schema |
| 04 | [API](04-api.md) | REST and WebSocket |
| 05 | [Synthetic market](05-mock-market.md) | The generator and its truth labels |
| 06 | [Features and screener](06-features-and-screener.md) | Indicators, the feature set, eligibility and ranking |
| 07 | [SIDDHI inference](07-siddhi-inference.md) | Volatility, regime, pattern hypotheses, plan outcomes, calibration |
| 08 | [Strategies and plans](08-strategies-and-plans.md) | Capital buckets and the playbooks |
| 09 | [Portfolio and risk](09-portfolio-and-risk.md) | Ledger, sizing, allocation, the risk gate |
| 10 | [Paper execution](10-paper-execution.md) | The broker simulator and its fill rules |
| 11 | [Evaluation and backtest](11-evaluation-and-backtest.md) | Metrics, honesty checks, reports |
| 12 | [Console](12-frontend.md) | The web console |
| 13 | [Testing and gates](13-testing-and-gates.md) | Tests, properties, the Phase 1 acceptance list |
| 14 | [Roadmap](14-roadmap.md) | Phases after this one |

Also: [decision records](adr/README.md) · [work packages](plan/work-packages.md) · [contract changes](plan/contract-changes.md) · [research sources](research/README.md).

If you read only three: 02, 07 and 09.

> Everything here runs on a synthetic market. Nothing in this project is financial advice, and no result measured on synthetic data says anything about profit in a real market.
