# Getting started

This page takes you from a fresh clone to a paper session in the console and a headless backtest. It assumes a macOS or Linux machine with a terminal.

> [!IMPORTANT]
> ARTHA SIDDHI runs on a **synthetic market**: every price is generated from a seed on your machine. There is no real data, no broker connection and no live trading in Phase 1. Nothing it shows is investment advice, and a result on the synthetic market says nothing about profit in a real one.

> [!NOTE]
> Every command on this page was run as written, from a fresh shell, in the [Phase 1 acceptance pass](../plan/reports/wp-42.md) and again on a fresh data folder in the closing pass ([wp-45](../plan/reports/wp-45.md)). The console is embedded in the `artha` binary when `web/dist` exists at build time; `make run` builds it first. If you build the binary yourself without `web/dist`, `/` answers with a "console not built" page and only the API is available.

## 1. Prerequisites

| Tool | Version | Used for |
|---|---|---|
| Rust | the toolchain pinned in `rust-toolchain.toml` (1.100.0, with `rustfmt` and `clippy`); `rustup` installs it on first use | the engine, the server, the `artha` command |
| Node.js and npm | 22 or newer | the console (`web/`) and this documentation site (`website/`) |
| Python | 3 | `tools/codemap.py` (the code map check) and the site's link checker |
| GNU Make and Bash | any recent | the `make` targets |

No database server is needed: state is kept in one SQLite file that the server creates. No account, key or network access is needed to run anything; Phase 1 makes no outbound network calls.

If you use conda, deactivate it or `unset CONDA_PREFIX` before building, because it can interfere with the Rust linker. The `make` targets do this for you.

## 2. Build and check

```bash
git clone https://github.com/Neo-Pragnya/ARTHA-SIDDHI.git
cd ARTHA-SIDDHI
make help        # lists every target
make check       # cargo fmt --check, clippy with warnings as errors, cargo test --workspace, code map check
```

`make check` compiles the whole Rust workspace and runs its tests, so the first run takes several minutes. Every target puts `~/.cargo/bin` on the `PATH` itself.

The console has its own check (it runs `npm ci` in `web/` on first use):

```bash
make web-check   # Biome, TypeScript, Vitest inside web/
```

`make gate` runs every check: `check`, `cases` (the case library and its example pages), `web-check`, `contracts`, `determinism`, `e2e` (the browser tests, on port 8797) and `docs-site`, and prints one line per target with its time. From a fresh clone with a fresh build folder it took 25 minutes in the closing pass, most of it compiling ([wp-45](../plan/reports/wp-45.md#final-gate-from-a-clean-clone)). The slow checks `make null-market` and `make market-stats` are separate.

## 3. Start the server and open the console

```bash
make run
```

`make run` installs the console's packages (`npm ci`), builds the console, then builds and starts the server in release mode (Ctrl-C stops it). The default address is `http://127.0.0.1:8787`, set by `server.bind` in [`config/artha.toml`](configuration.md#arthatoml-the-server-process). The server binds only to the loopback address unless remote access is explicitly allowed and an access token is set ([02 §13](../02-architecture.md#13-security-in-phase-1)).

The same thing without `make`:

```bash
cargo run --release -p artha -- serve                      # default runs
cargo run --release -p artha -- serve --preset exercise    # every new run that names no preset uses the exercise preset
```

`artha serve` also takes `--bind <address>`, `--config <dir>` (default `config`) and `--data-dir <dir>`. Any key of `config/artha.toml` can also be set from the environment, for example `ARTHA__SERVER__BIND=127.0.0.1:9000 cargo run --release -p artha -- serve`.

Open `http://127.0.0.1:8787` in a browser. The console opens on **Desk**. Every screen shows a `SYNTHETIC` badge in the top bar, because every API response carries `meta.synthetic = true` ([04 §1](../04-api.md#1-conventions)).

## 4. Run a paper session

1. Go to **Lab** (press `g` then `l`, or click *Lab* in the left rail) and choose **New paper run**.
2. Pick a seed, a number of sessions and the starting cash, and leave the rest at the defaults. Seed `2` with `5` sessions is a good first run: in the closing pass it made 11 plans, 13 risk decisions, 23 orders, 10 fills and 5 trades with the default settings (200 symbols, 20 burn-in sessions). Seed `7` is a poor first choice: its first five sessions have no setup at all, so a short seed-7 run shows only `no_setup` abstentions, with or without the exercise preset. That is a correct result, not a fault.
3. Press play in the top bar (or `Space`). Virtual time starts moving at the speed shown next to the play button (60× means one virtual minute per wall-clock second).
4. Watch **Desk**: candidates appear in the screener after the first scan, plans appear in the inspector, and orders and fills follow. Pause, step one minute (`.`), one scan (`Shift .`) or to the next bucket (`]`) with the buttons beside play. Keys `1` to `5` set the speed from 1× to 600×.

The same run can be created through the API ([04 §3](../04-api.md#3-runs-and-the-clock), [§11](../04-api.md#11-starting-runs-wp-32)):

```bash
curl -s -X POST http://127.0.0.1:8787/api/v1/runs \
  -H 'content-type: application/json' \
  -d '{"mode":"paper","seed":2,"sessions":5,"starting_cash":100000}'
curl -s -X POST http://127.0.0.1:8787/api/v1/runs/current/clock \
  -H 'content-type: application/json' -d '{"action":"play","speed":60}'
```

The speeds are 1, 10, 60, 300 and 600; `"speed":0` runs unpaced, as fast as the machine allows. Clock actions are `play`, `pause`, `step` and `stop`.

The walkthrough below replays a real first run on a scratch data folder: `artha serve` on port 8799, the health check, a paper run on seed 2 with five sessions played unpaced, and its evaluation (five trades, as above). The JSON answers are trimmed with `jq`. [Walkthroughs](walkthroughs.md) has all five.

![Animated terminal: artha serve, curl health, POST /runs with seed 2, play the clock at speed 0, read the clock and the evaluation](../assets/flows/walkthrough-first-run.svg#gh-light-mode-only)
![Animated terminal: artha serve, curl health, POST /runs with seed 2, play the clock at speed 0, read the clock and the evaluation](../assets/flows/walkthrough-first-run.dark.svg#gh-dark-mode-only)

The `POST /runs` answer comes after the run's **burn-in sessions** (20 by default) have been stepped: sessions before the first reported one in which the pipeline runs and calibration learns from shadow plans, but nothing is allocated, gated or filled. Add `"burn_in_sessions": 0` for a cold start, or `"preset": "exercise"` for an exercise run (below). `GET /api/v1/runs/current` shows the burn-in summary in `burn_in` once the first reported step has run.

Only one paper run can be active at a time. A run is deterministic: the same configuration and seed give the same run, whatever speed you play it at and however often you pause.

> [!TIP]
> If a run proposes few or no plans, that can be the correct result: the strategies only propose a plan when the estimated edge after costs clears a threshold. Burn-in sessions and shadow plans give calibration cases before the first reported session; in the [WP-32 measurement](../plan/reports/wp-32.md) (200 symbols, 5 seeds of 60 sessions, default settings) runs averaged 0.23 trades per reported session, and 15 % of sessions had a trade. To exercise orders, fills, the ledger and settlement whatever calibration concludes, use the **exercise preset**: `"preset": "exercise"` in `POST /runs`, `artha serve --preset exercise`, or `artha backtest --preset exercise`. It lowers the edge floor to −1 R, turns Kelly sizing off and risks a fixed 0.25 % per trade; its results say they are not about a strategy. See [Concepts](concepts.md#calibration-and-why-a-new-run-may-not-trade).

## 5. Run a backtest

A backtest runs the same engine headless, unpaced, over many seeds ([11 §8](../11-evaluation-and-backtest.md#8-backtest)):

```bash
artha backtest --seeds 1..20 --sessions 20
```

| Flag | Meaning | Default |
|---|---|---|
| `--seeds S` | the seeds to run: `1..3` (inclusive), `1,2,3` or `7`; each seed is an independent synthetic market | `1..3` |
| `--sessions N` | reported trading sessions per seed | 20 |
| `--universe N` | number of synthetic symbols, benchmark included | 200 (`universe_size` in `config/market.toml`) |
| `--label L` | a name for the report; reports with the same label family count towards the deflated Sharpe ratio | none |
| `--workers N` | worker threads, one seed per thread | cores − 1 |
| `--start-day YYYY-MM-DD` | first reported trading day | 2025-01-02 |
| `--burn-in-sessions N` | burn-in sessions before the first reported session (0 = none) | 20 |
| `--preset exercise` | the exercise preset (tests the machinery, not a strategy) | none |
| `--json` | print the whole report as JSON | off |
| `--timing` | after the report, print the wall time spent in each pipeline stage | off |
| `--keep-events` | store every event of each seed's run (plans, abstentions, decisions, orders), so the run can be followed in the API and the console; without it a backtest stores trades, session summaries and session-close portfolio rows | off |
| `--market-preset standard\|hard\|null` | the market: standard, weaker drift (0.35), or no directional term at all | `standard` |
| `--set KEY=VALUE` | change one configuration value by dotted key (repeatable), e.g. `policy.risk_per_trade=0.0025` | none |
| `--sweep KEY=V1,V2` | one report per value (repeatable: a grid); every point counts as a trial | none |
| `--strategies a,b` | enable only these playbooks | all enabled in `config/` |
| `--config DIR`, `--data-dir DIR` | configuration directory, data directory | `config`, `data_dir` of `artha.toml` |

Other configuration values are changed with `--set` or in the files under `config/` ([Configuration](configuration.md)). The [backtesting guide](backtesting.md) shows every method with a real command and its output: reading the report, many seeds, the three markets, comparing two reports seed by seed (`artha compare`), sweeps and the deflated Sharpe ratio, ablations, stress scripts and exact reproduction (`artha reproduce`).

From a clone, before installing the binary, put `cargo run --release -p artha --` in front of the sub-command:

```bash
cargo run --release -p artha -- backtest --seeds 1..3 --sessions 3 --universe 50
```

The command prints a short table per seed (trades, net return, expectancy, drawdown; expectancy reads `n<30` below 30 trades) and the spread across seeds, and stores a report you can open in **Lab → Backtests**. A backtest can also be started from the console or with `POST /api/v1/backtests` ([04 §8](../04-api.md#8-evaluation-truth-backtests)).

![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.svg#gh-light-mode-only)
![Animated terminal: artha backtest over seeds 1 to 3 with the exercise preset, one row per seed, the spread across seeds and the notice](../assets/flows/walkthrough-backtest.dark.svg#gh-dark-mode-only)

Two rules keep backtests honest ([13 §5](../13-testing-and-gates.md#5-rules-that-prevent-self-deception)):

- Seeds 1–100 are for development. Seeds 1001–1100 are held out and are run only for a report, never while changing parameters.
- Every configuration you try is counted. The deflated Sharpe ratio in the report uses that count, so trying many settings and keeping the best one is visible in the numbers.

## 6. Other sub-commands

The `artha` binary has these sub-commands (`artha <command> --help` lists every flag).

| Command | What it does |
|---|---|
| `artha serve [--bind A] [--preset exercise]` | start the API server and the embedded console |
| `artha backtest …` | run a headless backtest over seeds and sessions (flags above) |
| `artha gen [--seed N] [--sessions N] [--universe N] [--symbol T]` | generate synthetic sessions and print a summary, or one symbol's minute bars as CSV |
| `artha report [ID] [--json]` | list stored backtest reports, or print one |
| `artha compare A B [--unpaired]` | compare two stored reports seed by seed ([Backtesting §5](backtesting.md#5-changing-one-thing---set-and-artha-compare)) |
| `artha reproduce ID` | rerun a stored report's seeds and check the config and output hashes |
| `artha case list\|run\|check\|doc\|bless` | the case library: one worked example per rule ([examples](../examples/README.md)) |
| `artha openapi [--out FILE] [--check]` | print the OpenAPI document, write it, or fail when `web/openapi.json` is out of date |

## 7. Where output goes

Everything a run writes goes under the data directory, `data/` by default (`data_dir` in `config/artha.toml`). The folder is ignored by git.

| Path | What it holds |
|---|---|
| `data/artha.db` | the SQLite database: runs and their resolved configuration, plans, decisions, orders, fills, ledger entries, trades, evaluation, daily inference and screener snapshots, backtest reports ([02 §8](../02-architecture.md#8-storage)) |
| `data/runs/<report_id>/report.json` | each backtest report as JSON (the CLI prints the path on its `file` line) |
| `data/logs/artha.log` | structured JSON log lines (when `log.json_file = true`), each inside a `run` span with the run id and seed. At the default level it holds only warnings and start-up lines; `RUST_LOG=info,artha_engine::event=debug` adds one line per decision-chain event ([Debugging](debugging.md#6-debug-logging-and-per-stage-timing), [02 §12](../02-architecture.md#12-observability)) |

Bars and quotes are **not** stored. A run's market is a pure function of its market configuration and seed, so the server regenerates it when you open a stored run. That keeps a 200-symbol, 60-session run to a database of a few megabytes.

To start again from nothing, stop the server and delete `data/`.

## 8. Next

- [Concepts](concepts.md): what each stage of the pipeline does and the words the console uses.
- [Console tour](console-tour.md): one section per screen.
- [Configuration](configuration.md): the files in `config/` and the settings worth knowing.
- [Backtesting](backtesting.md): the backtest methods, each with a real command and its output.
- [Walkthroughs](walkthroughs.md): animated replays of real commands, from the first run to the null-market check.
- [Worked examples](../examples/README.md): one small scripted run per rule, with its real numbers.
- [Debugging](debugging.md): following a plan, reproducing a run, logs and timing.
- [Glossary](glossary.md).
- The specification, starting with [vision and scope](../01-vision-and-scope.md) and [architecture](../02-architecture.md).
