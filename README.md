# ARTHA SIDDHI · अर्थसिद्धि

> Discovering opportunity within uncertainty.

A research and paper-trading platform for US equities. A Rust engine observes a market, screens it, infers regimes and patterns with stated uncertainty, proposes conditional trade plans, sizes them against a capital plan, passes them through a deterministic risk gate, executes them against a built-in broker simulator and measures the outcome. A browser console shows every step and the evidence behind it.

**Status: Phase 1 — synthetic market, paper trading and backtesting. No real data, no broker, no live trading.** Nothing here is financial advice, and results on a synthetic market say nothing about profit in a real one.

- **ARTHA** — Algorithmic Research, Trading and Hybrid Analytics: the application.
- **SIDDHI** — Stochastic Inference for Dynamic Discovery and Heuristic Intelligence: the reusable intelligence.

## Start

```bash
make run        # builds the console, starts the server, prints the address (default http://127.0.0.1:8787)
```

Then open the console, go to **Lab**, start a paper run, and press play.

```bash
artha backtest --seeds 1..20 --sessions 20     # headless, writes a report you can open in Lab
make gate                                      # every check
```

## Read

The specification is in [docs/](docs/README.md); start with [vision and scope](docs/01-vision-and-scope.md) and [architecture](docs/02-architecture.md). Contributors and coding agents: [AGENTS.md](AGENTS.md).
