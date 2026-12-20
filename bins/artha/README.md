# artha (binary)

The command-line entry of ARTHA SIDDHI: the server, headless backtests, the case library and the contract check. It is the only crate that uses `anyhow`. Everything it runs is on the synthetic market and says so.

## Layout

| File | Holds |
|---|---|
| `src/main.rs` | `Cli` and `Cmd` (clap): global `--config` (default `config`), `--data-dir`, `--cases` (default `cases`) |
| `src/commands.rs` | `serve`, `backtest` (seeds, sessions, universe, start day, burn-in, `--preset`, `--market-preset`, `--set`, `--sweep`, `--strategies`, `--keep-events`, `--timing`, `--jobs`), `compare`, `reproduce`, `gen`, `report`, `openapi` |
| `src/case_cmd.rs` | `artha case list|run|check|doc|bless` ([docs/11 §10](../../docs/11-evaluation-and-backtest.md)) |
| `src/config.rs` | Loads `config/*.toml` with `ARTHA__SECTION__KEY` environment overrides (figment) |
| `src/logging.rs` | JSON logs to `<data>/logs/artha.log`; `RUST_LOG` filters |

## Sub-commands

`serve` · `backtest` · `compare A B [--unpaired]` · `reproduce <report>` · `gen` · `report [id]` · `case …` · `openapi [--check | --out <file>]`. `artha <cmd> --help` lists every flag; the [getting-started](../../docs/guides/getting-started.md), [backtesting](../../docs/guides/backtesting.md) and [debugging](../../docs/guides/debugging.md) guides show each with real output.

## Invariants

- `serve` binds to loopback only unless `server.allow_remote = true` and an access token is set (`check_bind`).
- `backtest` prints the expected peak memory (`workers × expected_worker_memory_mb(symbols)`) to stderr before it starts.
- Report and run labels: the `exercise: ` and `null market: ` prefixes go on each seed's run label, not on the report label.
- A run id comes from the wall clock, so CLI output hashes are compared per run, never across two invocations; `reproduce` compares config and output hashes of the stored runs.
- Exit codes: 0 success, 1 failure (an error prints `artha: <error>` on stderr; a failing case, an incomplete catalogue or a stale page also exits 1, which `make` then reports as its own exit 2).

## Tests

`cargo test -p artha` — `tests/cli.rs`: a short backtest writes its report, `--keep-events` stores the whole run, `serve` answers health in under 3 s (A2), a non-loopback bind is refused, the committed `web/openapi.json` is current, and `case run --dump` exits cleanly when its reader closes the pipe.
