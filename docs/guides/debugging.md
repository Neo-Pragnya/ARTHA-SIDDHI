# Debugging

This page is for the moment something looks wrong: a run that never trades, a number that does not add up, a screen that disagrees with the API. It says where things are, how to reproduce a run exactly, how to follow one plan from candidate to trade, and which switches give more detail. Every command and output on this page was run on `phase-1` during the [Phase 1 acceptance pass](../plan/reports/wp-42.md) or, for the null market, the presets, the case library and the backtest methods, by the packages that built them ([wp-44](../plan/reports/wp-44.md), [wp-46a](../plan/reports/wp-46a.md), [wp-46b](../plan/reports/wp-46b.md)); the closing pass ([wp-45](../plan/reports/wp-45.md)) re-ran the command-line ones on the final tree (`gen`, `report`, `case list|run|check`, `backtest` with a misspelt `--set` key, the presets, `--timing` and `--sweep`, `compare` paired and `--unpaired`, `reproduce`, `openapi --check`): each behaved as shown. The API examples of §2–§4 come from the acceptance pass, when burn-in was 5 sessions; the same bodies now run 20 burn-in sessions, so their ids and numbers differ (seed 7's first sessions have no setup at all; use seed 2 to see plans). Output is trimmed, never edited; run ids, which come from the wall clock, differ on every run.

> [!IMPORTANT]
> Everything here is about a **synthetic market** generated on your machine. A result, a trade or a calibration number on it says something about the code and the generator, not about any real market, and nothing on this page is investment advice.

## 1. Starting, stopping, and where things are

| What | Command |
|---|---|
| Console and server, release build | `make run` (runs `npm ci` and builds `web/dist`, then `cargo run --release -p artha -- serve`; Ctrl-C stops it) |
| Server only, exercise preset for new runs | `cargo run --release -p artha -- serve --preset exercise` |
| A second server next to the first | `ARTHA__SERVER__BIND=127.0.0.1:9000 cargo run --release -p artha -- serve --data-dir /some/other/dir` |
| Headless backtest | `cargo run --release -p artha -- backtest --seeds 1..3 --sessions 20` |
| Stored backtest reports | `cargo run --release -p artha -- report` (list) or `… report <report_id>` |
| One symbol's minute bars, as CSV | `cargo run --release -p artha -- gen --seed 7 --sessions 1 --symbol <TICKER>` |

The server answers `GET /api/v1/health` as soon as it listens (413 ms after start in the acceptance pass). It binds to `127.0.0.1:8787` by default and refuses a non-loopback address unless `server.allow_remote = true` and an access token are both set.

| Path (under `data_dir`, default `data/`) | Holds |
|---|---|
| `artha.db` (plus `-wal`, `-shm`) | SQLite: runs with their full resolved configuration, plans, abstentions, allocations, decisions, orders, fills, ledger, positions, trades, portfolio snapshots, screener and inference rows, resolutions, truth, summaries and backtest reports |
| `runs/<report_id>/report.json` | each backtest report as JSON; the CLI prints the path on its `file` line |
| `logs/artha.log` | JSON log lines (when `log.json_file = true`); see [§6](#6-debug-logging-and-per-stage-timing) |

Bars and quotes are never stored: a run's market is a pure function of its configuration and seed, and the server regenerates it when a stored run is opened. To start from nothing, stop the server and delete `data/`.

> [!NOTE]
> A **backtest** stores, by default, only each seed's trades, session summaries and session-close portfolio rows, so `GET /runs/<backtest run id>/plans` is empty. To follow a plan, run the backtest with `--keep-events`, or use a paper run (it stores everything) with the same seed and configuration.

## 2. Reproducing a run from its seed and configuration hash

A run is a pure function of its resolved configuration, which includes the seed. `GET /api/v1/runs/{id}` returns the whole configuration and its `config_hash`; the same body to `POST /runs` gives the same hash and the same run, at any speed and with any pausing.

```bash
curl -s -X POST http://127.0.0.1:8787/api/v1/runs -H 'content-type: application/json' \
  -d '{"mode":"paper","seed":7,"sessions":3,"label":"guide default"}'
# → "id":"run_aancsjzllyia", … "config_hash":"ebec6eea0788d2adf34ee69657b97f245028775d9f2c04fadeec751794344241"
curl -s -X POST http://127.0.0.1:8787/api/v1/runs/current/clock -H 'content-type: application/json' \
  -d '{"action":"play","speed":0}'
```

Running the same body again gave `run_aancsjzuysib` with the same `config_hash`, and both runs' plans (four, shadow plans included) hashed to the same value. Two things to keep in mind:

- The hash covers every section of `market.toml`, `screener.toml`, `siddhi.toml`, `strategies.toml` and `policy.toml`, plus `start_day`, `sessions`, `burn_in_sessions` and `starting_cash`. A changed file under `config/` changes the hash, so a stored run is reproducible only with the configuration stored with it, not with whatever `config/` holds today. Copy the `config` object of `GET /runs/{id}` into the body (sections are accepted whole) to rebuild it exactly.
- A backtest report's `config_hash` is computed with `seed = 0`, so every seed of one report shares it. Each seed's own run (listed under `GET /runs`) carries its seed.

## 3. Following one plan from candidate to trade

### In the console

1. **Desk.** The screener lists the scan's candidates; `P` marks a symbol with a plan. Select it: the inspector shows the regime, the day-type hypotheses with their calibration status, and the symbol's plans. Drag the inspector's left edge (or focus it and use the arrow keys) to widen it.
2. **Plans.** Select the plan's row. The inspector shows its **trail**: plan, allocation (the quantity and the **binding** bound), risk decision (every check, failed ones first), orders, fills and the trade result.
3. **Orders.** The entry, the stop loss and the take profit, their relations (one cancels the other) and each fill with its reference price and slippage.
4. **Symbol**: the chart with the plan's markers, and the **Truth** tab for sessions the clock has passed.

### Through the API

`GET /runs/{id}/plans/{plan_id}` returns the whole chain in one answer: `plan`, `allocation`, `decision`, `orders`, `fills`, `trade` and `resolution`. From the exercise run `run_aancsjxsobqa` (seed 7, 5 sessions, 200 symbols; run ids are made from the wall clock, so yours differ, but the same body gives the same plans, ids and prices):

```bash
R=run_aancsjxsobqa; U=http://127.0.0.1:8787/api/v1/runs/$R
curl -s "$U/trades" | jq '.data[0] | {id, plan, ticker, qty, entry_px, exit_px, net, r, exit_reason}'
```

```json
{ "id": 5, "plan": 27, "ticker": "ZETF", "qty": 670, "entry_px": 14.95, "exit_px": 15.05,
  "net": 66.608458, "r": 1.4202229850746266, "exit_reason": "session_end" }
```

```bash
curl -s "$U/plans/27" | jq '.data | {plan: .plan | {id, strategy, bucket, status, entry, stop_px, targets},
  allocation: .allocation | {qty, binding, qty_by_risk, qty_by_position_cap, qty_by_bucket},
  approved: .decision.approved, orders: [.orders[] | {id, role: .intent.role, status, filled_qty, avg_px}],
  fills: [.fills[] | {order, qty, px, ref_px, slippage_bps}], resolution}'
```

```text
plan        id 27, range_break_long v1, bucket afternoon, status closed,
            entry stop_limit trigger 14.94 limit 14.95, stop_px 14.87, target 15.08 (frac 1.0)
allocation  qty 670, binding position_cap (qty_by_risk 2379, qty_by_position_cap 670, qty_by_bucket 910)
decision    id 8, approved true, 2025-01-07T19:25 (every check passed)
orders      13 entry filled 670 @ 14.95 (19:27); 14 stop_loss and 15 take_profit cancelled (reason "exit: SessionEnd");
            19 exit filled 670 @ 15.05 (20:51)
fills       7: buy 670 @ 14.95, ref 14.93, 13.4 bps; 10: sell 670 @ 15.05, ref 15.07, 13.3 bps, fees 0.391542
trade       net +66.61, r 1.42, exit_reason session_end, hold 84 min
resolution  outcome timeout, r 1.714 (the plan's own yardstick, at its time stop, before costs and the session exit)
```

The trade's `r` (1.42, after slippage and fees, exit at the session close) and the resolution's `r` (1.71, the plan's own price path to its time stop) answer different questions and are not expected to agree. The other list endpoints take filters: `plans?status=&shadow=&strategy=&bucket=&symbol=&day=`, `decisions?approved=&code=`, `orders?status=&symbol=`, `fills?symbol=`, `abstentions?strategy=&code=&day=`, `ledger?kind=`, all with `limit` (at most 500), `offset` and `cursor`; every list envelope carries `meta.total` (WP-46a).

To check the money rather than one plan, replay the ledger: the first entry is the opening deposit of `starting_cash`, the running sum of `amount` must equal `portfolio.cash`, each sale settles on the next trading day, and the sum of each order's fills must equal its `filled_qty`. The acceptance pass did this by hand for two exercise runs; every check held ([report](../plan/reports/wp-42.md#reconciliation)).

## 4. Reading an abstention, a rejection, shadow plans and burn-in

**Abstention.** A setup that was forming but did not become a plan. `code` says which rule stopped it, `detail` lists the evidence with each threshold:

```bash
curl -s "$U/abstentions?limit=1" | jq '.data[0] | {symbol, as_of, strategy, code, detail: [.detail[] | {key, value, note}]}'
```

```text
symbol 120, 2025-01-08T20:40, power_hour_long, code no_setup
  intraday.ret_open_sigma   0.843  ">= 0.8: pass"
  intraday.range_pos        1.0    ">= 0.65: pass"
  intraday.ret_open_sigma   0.843  ">= 1: fail"      ← the stricter of the playbook's two conditions failed
  intraday.efficiency_30m   0.419  ">= 0.4: pass"
```

The codes are `not_warm`, `stale_data`, `low_confidence`, `halted`, `no_setup`, `negative_edge`, `outside_bucket`, `regime_blocked`, `costs_exceed_edge` and `burn_in`. A run with only `no_setup` abstentions on its first days is not broken: seed 7 has none of the patterns the playbooks look for on 2 and 3 January 2025 (see the table in [§9](#9-if-you-see-x-look-at-y)).

**Rejection.** A plan the risk gate refused. The failed check names the rule and, for a zero quantity, the bound that left nothing:

```bash
curl -s "$U/decisions?approved=false&limit=1" | jq '.data[0] | {id, subject, failed: [.checks[] | select(.passed|not)]}'
# → {"id":7,"subject":{"type":"plan","plan":26},"failed":[{"code":"zero_quantity","passed":false,"value":0.0,"limit":0.0,"binding":"min_notional"}]}
```

Check values are in the gate's own units: fractions of equity for the loss and drawdown limits, dollars for exposure and open-risk caps, shares for the liquidity cap and the zero quantity ([09 §5](../09-portfolio-and-risk.md)).

**Shadow plans.** Well-formed setups that failed the edge rule (or a per-scan cap). They are never sized (`qty` and `binding` are `null`) and never reach the gate; the engine follows each one as if one share had been bought, and its resolution feeds calibration. List them with `shadow=only` (`include` for both; `true` is refused with a 400). From a default run (`run_aancsjzllyia`):

```bash
V=http://127.0.0.1:8787/api/v1/runs/run_aancsjzllyia
curl -s "$V/plans?shadow=only&limit=2" | jq '.data[] | {id, ticker, status, shadow_reason, qty, exp_r_net: .outcome.exp_r_net, p: .outcome.p_target.p}'
# → {"id":23,"ticker":"ZZPA","status":"shadow","shadow_reason":"costs_exceed_edge","qty":null,"exp_r_net":-0.1589,"p":0.4111}
# → {"id":22,"ticker":"ZSEA","status":"shadow","shadow_reason":"costs_exceed_edge","qty":null,"exp_r_net":-0.5685,"p":0.4063}
```

An abstention whose setup was kept as a shadow plan has `plan` set (the console links it); one that was not chosen (the per-scan cap) has `plan: null`. An exercise run has almost no shadow plans, because its edge floor of −1 R lets nearly every setup through.

**Burn-in.** The first `burn_in_sessions` (20 since WP-47; 5 before) sessions before `start_day` are stepped during `POST /runs` (about 1.8 s for 200 symbols on top of the warm-up), so calibration starts with data. They are never stored or streamed; their summary is in `GET /runs/{id}` (this example is from a 5-session burn-in):

```json
"burn_in": {"sessions": 5, "plans": 19, "entered": 8, "resolved": 19,
  "by_strategy": [{"strategy": {"id": "orb_long"}, "entered": 3, "target": 1, "stop": 2, "timeout": 0},
                  {"strategy": {"id": "power_hour_long"}, "entered": 5, "target": 0, "stop": 3, "timeout": 2}]}
```

`GET /runs/{id}/evaluation/calibration` says how many of its cases came from burn-in (`from_burn_in`) and from shadow plans of the reported sessions (`from_shadow`). `"burn_in_sessions": 0` gives a cold start.

**Few cases.** While the pooled calibration set has fewer than 20 cases, a plan's `P(target)` is `uncalibrated` but moved towards the observed target rate; its evidence carries `calibration.level_delta` (the gap between the observed rate and the mean raw probability), `calibration.level_weight` (`n / (n + 20)`) and `calibration.level_n`. Under `siddhi.outcome_entry_model = "conditional"` a plan whose entry was reached by fewer than 256 simulated paths carries `outcome.low_entry_support = 1`, and its outcome estimate is the `immediate` one ([07 §6.2](../07-siddhi-inference.md)).

**Regime probabilities** are never below 0.01 (the `regime_prob_floor` of 0.04 mixed with uniform), and each fitted state is named with a soft membership row, so two states sharing a name no longer leave another regime at zero ([07 §3](../07-siddhi-inference.md)).

## 5. The exercise preset, and what it does not tell you

`"preset": "exercise"` (or `artha serve --preset exercise`, `artha backtest --preset exercise`) sets the edge floor to −1 R, turns Kelly sizing off and risks a fixed 0.25 % per trade. Nothing else changes. Its run labels start `exercise: ` and every report carries a notice.

It tells you that the machinery works: plans are sized, the gate decides, orders work and fill on the tick, brackets cancel each other, the ledger adds up and sales settle on the next day. It does **not** tell you anything about a strategy: it trades setups the model itself expects to lose on, so its returns, expectancy and Sharpe ratio are meaningless as measures of edge. Use a default run, and held-out seeds 1001–1100 only for a final report, for that.

### The null market and the hard market

`"market_preset": "null"` (or `artha serve --market-preset null`, `artha backtest --market-preset null`) sets `market.drift_scale = 0`: the generator keeps its volatility, regimes, day types, volume and timing but loses every directional term ([05 §4.1](../05-mock-market.md)). No rule can have an edge there, so it is the place to look for platform defects: a positive result before costs on the null market points at look-ahead, optimistic fills or a counting error, not at a strategy. `make null-market` runs the two checks and the three-market measurement of [13 §5](../13-testing-and-gates.md) rule 9 (about 160 s after the build on a 32-core machine; seeds run in parallel):

```bash
make null-market
# check 1 (seeds 1-80): a measurement row, the power floor (trades, entered cases), then one line per condition
#   C1 trades, R before costs (mids)     n    383  mean +0.0218  target +0.0000  SE 0.0650  z +0.34  detectable edge (3 SE) 0.1950  PASS
#   with n, mean, target, SE clustered by seed, z, the smallest detectable edge (3 SE), the verdict; then the wall time
# check 2 and the three-market table (seeds 1-10): trades, trades per session, mean R before and after costs with
#   90 % bootstrap intervals, the cases' mean R with its SE (clustered by seed-session) and z
```

How to read a failure: compare R at mids with R after costs trade by trade. A fill outside its bar, an entry at or before the plan's own bar, or a resolution that exits better than the broker would are the defects found so far (the shadow timeout exit, fixed in WP-44). The exercise preset gives only about 0.05–0.08 trades per seed-session on the null market, which is why check 1 runs 80 seeds and refuses to give a verdict below 300 trades and 1,000 entered cases (*underpowered*): on 10 seeds (23–33 trades) the standard error of the mean is about 0.22 R, and a correct platform failed the old "mean after costs below 0" condition about one time in three. A failure now means a mean more than 3 seed-clustered standard errors from its target, which is a defect to find.

`"hard"` (0.35) keeps a weak drift; results there show how much of a playbook's result depends on the strength of the generator's edges.

**The two presets are independent.** `preset` (`exercise` or none) changes the policy; `market_preset` (`standard`, `hard`, `null`) changes the generator. They combine: `artha backtest --preset exercise --market-preset null` is check 1 of `make null-market`. In the console the Lab's *New paper run* and backtest forms have a market preset select; a run on the null market shows a `NULL` mark in the global bar and the null-market notice on its reports, and an exercise run shows `EXERCISE`. A null-market run's label starts `null market: ` (before `exercise: ` when both apply).

**What `make null-market` prints now** (the sized check of the 2026-12-20 amendment, run on c5c46cb plus the amended test; log in the workbench, `logs/null-market-amended/`): check 1 on seeds 1–80: 383 trades (all priced at mids), 1,546 entered cases, power floor met; C1 mean R before costs +0.0218, SE 0.0650, z +0.34; C2 mean R after costs −0.0705 against minus the mean cost −0.0923, SE 0.0572, z +0.38; C3 mean case R at mids +0.0269, SE 0.0382, z +0.71; all pass; smallest detectable edges 0.195, 0.172 and 0.115 R. Check 2 passes (2 trades in 600 seed-sessions). The three-market table on seeds 1–10 is unchanged (null row +0.214 after costs on 33 trades — the value on which the old C2 kept failing). Before the amendment C2 had failed on every run since WP-44 ([wp-45](../plan/reports/wp-45.md#measurements)); no defect was ever found behind it.

## 6. Debug logging and per-stage timing

**Log levels.** The server and the CLI read `RUST_LOG` (default `info`, or `log.level` of `artha.toml`). Each run's lines sit inside a `run` span with the run id and seed. Two targets are worth knowing:

| Target | What it adds |
|---|---|
| `artha_engine::event=debug` | one line per decision-chain output event: `plan_proposed`, `plan_status_changed`, `abstained`, `allocation_decided`, `risk_decided`, `order_updated`, `filled`, `trade_closed`, `plan_resolved`, `kill_switch_changed`, `data_fault`, each with `seq`, `ts`, `kind` and the event body as JSON |
| `artha_engine::event=trace` | every other output event too (bars, features, screener rows, inference); very large |
| `artha_engine::stage=debug` | the per-stage spans as log lines (they are always timed, see below; this only prints them) |

```bash
RUST_LOG=info,artha_engine::event=debug cargo run --release -p artha -- backtest --seeds 7 --sessions 3 --universe 50 --preset exercise 2>events.txt
```

```text
DEBUG run{run=run_aancsjypjvqa seed=7}: output event seq=16202 ts=2025-01-06T20:35:00.000Z kind=abstained
      body={"as_of":"2025-01-06T20:35:00.000Z","code":"no_setup","detail":[…],"strategy":{"id":"power_hour_long","version":1},"symbol":39,…}
```

The same lines go to `data/logs/artha.log` as JSON (that 3-session run wrote 4.3 MB). Send the terminal copy to a file (`2>events.txt`) or it scrolls past.

**Per-stage timing.** Every kernel stage runs inside a span (`artha_engine::stage`): `session_open`, `broker`, `manage`, `features`, `screen`, `infer`, `propose`, `allocate`, `gate`, `checkpoints`, `limits`, `session_close`. The process records their wall times whatever the log level.

- `artha backtest … --timing` prints the table after the report:

  ```text
  stage          count     total ms   share   p50 ms   p99 ms
  session_open        8         12.5    1.7%   0.5945   3.4455
  broker           4140         18.8    2.6%   0.0044   0.0070
  features         4140         18.6    2.5%   0.0044   0.0114
  screen            588        155.7   21.2%   0.2622   0.3034
  infer             588        400.7   54.5%   0.6827   0.7283
  propose           588        118.5   16.1%   0.0511   4.2129
  …
  (wall time on the worker threads, summed; the market generation and the store are not stages)
  ```

- `GET /api/v1/metrics` gives the same rows for everything the server has run since it started, in `stages`, next to `step_ms_p50`, `step_ms_p99`, `events_per_sec`, `queue_depth`, `store_lag_events` and the WebSocket client counts:

  ```json
  {"stage": "screen", "count": 744, "total_ms": 246.06, "p50_ms": 0.297, "p99_ms": 1.589}
  ```

The minute-close budget of [02 §10](../02-architecture.md#10-performance-budgets) is per symbol; divide a stage's per-call time by the universe size to compare.

## 7. Tests

| What | Command |
|---|---|
| One crate | `cargo test -p artha-exec` (any crate name from `crates/`; add `--test broker` for one file, a test name to filter) |
| The Rust workspace | `cargo test --workspace` (or `make check`, which adds fmt, clippy and the code map check) |
| Determinism and look-ahead | `make determinism`: `cargo test --release -p artha-engine --test determinism` (double run over three seeds, stepping units, mixed stepping, **shifted future**: `a_different_future_leaves_the_output_prefix_unchanged`, truth isolation) and `cargo test --release -p artha-api --test determinism` (stepping and pacing through the server) |
| Ledger and fill properties over 20 seeds × 20 sessions, with the kernel's debug checks on | `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test --release -p artha-engine --test invariants -- --ignored --nocapture` (about 5 s after the build on a many-core machine, one thread per seed; 1,914 trades and no failure in the acceptance pass) |
| Console unit tests | `cd web && npm run check` (Biome, TypeScript, Vitest) |
| Console in a browser against fixtures | `cd web && npx playwright test` (set `AS_E2E_PORT` if 5173 is taken) |
| Console against the real server | `make e2e` (builds the binary, serves on port 8797 with a data folder under the build directory) |
| The case library | `make cases` (every case, its stored hash, the catalogue, then `make case-docs-check`; about 4 s wall for 160 cases on a many-core machine) and `cargo test -p artha-api --test library --test example_pages` (completeness, `shows` links and the example pages' structure) |
| The null market | `make null-market` (slow, about 160 s: the two checks of [13 §5](../13-testing-and-gates.md) rule 9, release build, one check at a time, seeds of a check in parallel) |
| The generator's statistics | `make market-stats` (the targets of [05 §11](../05-mock-market.md) and the null market's generator test, release) |
| Everything | `make gate` |

In a debug build the kernel checks its own ledger and fill rules after every step and stops the run with a message such as `stop sell fill 60 above its stop` when one fails. That message is the thing to look at first: the step, symbol and order it names are reproducible with the same configuration.

Set `CARGO_TARGET_DIR` to a folder outside the repository if you keep several clones; each build directory grows to tens of gigabytes.

### The case library

A case ([11 §10](../11-evaluation-and-backtest.md)) is the smallest reproducible run of one rule, and the best starting point for a bug report: copy the nearest case, change the script or the command until it shows the problem, and run it.

```bash
artha case run fill.stop_gap
# PASS  fill minute=77 px=47.0 qty=100 ref_px=49.0 role=stop_loss slippage_bps=408.163265306 symbol=3  [1 matched]
#       rule     after the halt the bar opens below the stop: the gap rule fills at the open, about 4 % below the stop
# hash      main 1cbd34e9abbe0bf9 (stored 1cbd34e9abbe0bf9) ok
artha case run fill.stop_gap --dump fill          # every fill row as a JSON line (any row kind; `unit` for a unit case)
artha case run path/to/my_case.toml --keep        # a case file anywhere; --keep stores the runs for the console
artha case check --group fill                     # one line per case, then the totals
make cases                                        # the whole library, the catalogue check and the stale-page check
make case-docs                                    # regenerate the example pages after a case or behaviour change
```

Every case has a worked page in [docs/examples](../examples/README.md): the setup, the commands, each step of the run with its numbers (plans, sizing bounds, abstentions, risk decisions with all 27 checks, orders, fills with the bar they filled on, ledger entries, trades), the expectation table and the rule. When a case fails, its page shows what it produced when it last passed, so a diff of the `--dump` rows against the page shows what changed. `make case-docs-check` (part of `make cases`) fails when a page differs from what `artha case doc` would write now. After an intended change, run `make case-docs` and commit the pages with it.

For backtests (seeds, markets, `--set`, sweeps, `artha compare`, `artha reproduce`, keep-events and timing), see the [backtesting guide](backtesting.md).

A case that fails with `output hash differs from the stored one` while its expectations still hold means the run's behaviour changed: compare the rows with `--dump`, and if the change is intended, `artha case bless <id>` after review. A case's expectations are matched against rows, not the raw events; the row kinds and their joined fields are in [11 §10.2](../11-evaluation-and-backtest.md).

## 8. Regenerating the code map and the API types

- `make codemap` rewrites `CODEMAP.md` from the public items of every crate; `make check` fails while it is out of date.
- `make contracts` regenerates `web/openapi.json` from the server (`artha openapi --out web/openapi.json`) and `web/src/lib/schema.d.ts` from it (`npm run contracts`), and fails when either was out of date, so commit what it wrote. `cargo run -p artha -- openapi --check` only checks.

## 9. If you see X, look at Y

Built from problems actually met while building and accepting Phase 1.

| You see | Look at |
|---|---|
| A run with no plans at all | `GET …/abstentions?code=no_setup`: if every abstention is `no_setup`, the market had no setups (seed 7 has none on its first two days). Run more sessions or another seed. If the codes are `costs_exceed_edge` or `negative_edge`, the model sees no edge: look at `plans?shadow=only`, or use the exercise preset to test the machinery |
| `POST /runs` takes about three seconds | burn-in (20 sessions) runs inside the request; `"burn_in_sessions": 0` for a cold start |
| A debug build stops with "… fill … above its stop" or "… below its limit" | the kernel's fill-rule check (`artha-engine/src/limits.rs`, `check_fill_rules`). A stop that triggers inside a bar may fill at a worse price in that bar ([10 §3.6](../10-paper-execution.md)); the check allows that only for the bar that triggered it. Any other case is a broker defect |
| A cancelled order showing `0 / 0` | an OCO member cancelled because its sibling filled (`reason: oco`) or a child whose parent never filled; the Orders screen adds "sibling filled" or "parent not filled" |
| Cash that does not reconcile by exactly `starting_cash` | the opening deposit is the first ledger entry; replay from 0, not from `starting_cash` |
| `GET …/plans` empty for a backtest run | backtests store only trades, summaries and session-close portfolio rows unless run with `artha backtest --keep-events` or `"keep_events": true` in `POST /backtests` (the console's backtest form has no such switch); use a paper run |
| `400 … unknown variant 'true'` on `plans?shadow=` | the values are `only`, `exclude` (default) and `include` |
| `expectancy_r` or `sharpe` is `null` in a backtest report; the CLI prints `n<30` | fewer than 30 trades in every seed; the spread covers only seeds with a value, and none had one |
| The Truth tab was revealed, but after a restart the run says it was not | runs revealed by a binary older than WP-42 (store migration 0003 added `truth_revealed`) |
| "console not built" at `/` | the binary was built without `web/dist`; run `make run`, or `cd web && npm ci && npm run build` before `cargo build`. Since WP-45 `crates/artha-api/build.rs` makes cargo recompile when `web/dist` appears or changes; with an older checkout, `touch crates/artha-api/src/console.rs` and build again |
| `make run` or `artha serve` fails to bind | another server holds the port: `lsof -nP -iTCP:8787 -sTCP:LISTEN`, or use `--bind` or `ARTHA__SERVER__BIND` |
| `make e2e` fails before any test | port 8797 in use, or a stale `e2e-data` folder under the build directory |
| The console's clock frames arrive about ten per second at 600× | the `clock` channel is throttled to 10 per second by design; bar, plan and order frames go out right after each step |
| Lists that stop at 500 rows | the server's page size; since WP-46a every list takes `offset` and reports `meta.total`; since WP-46c the console pages ("Showing 500 of 1,234", **Load more**). `GET /config/keys` alone answers with `meta.total` `null` before WP-45 |
| A case fails with `output hash differs` | the run's output changed although its expectations hold; `artha case run <id> --dump <kind>` and compare, then `artha case bless <id>` if the change is intended (§7) |
| `catalogue UNCOVERED` from `artha case check` | a catalogue member has no case: add one, or for a non-enum member that cannot be constructed, list it with the reason in `cases/uncovered.toml` |
| Peak memory over 400 MB on a 200-symbol run | one backtest worker of 200 × 60 peaks at about 195 MB footprint since WP-44 (streamed warm-up); the budget is per worker, so `--workers 5` needs about 950 MB. `artha backtest` prints its expectation first |
| An edge on the null market (`null market:` label, `NULL` mark) | a platform defect: look-ahead, optimistic fills or a counting error; run `make null-market` and see §5 |
| A young playbook never trades although its `p` looks fine | its offset is not yet trusted: the interval is widened by `(1 − w)·|δ|` ([07 §7.2](../07-siddhi-inference.md)), so `exp_r_net_lo` is low and Kelly gives zero; the report's `offset_delta` and `offset_weight` show it |
| Brier score above the base-rate baseline in a report | calibration has too few cases: most `p_target` values are `uncalibrated` or `shrunk`. On held-out seeds the stated probabilities now beat the base rate by a small margin (A9, since WP-47); on short runs or the hard market they may not |
| A sweep's `GET /backtests/sweeps/{id}` answers 404 | the sweep has a point still queued or running; its reports are listed by `GET /backtests`. The console polls until every point is done |
| `artha compare` refuses with "cannot be paired" | the two reports ran different seeds, sessions, first day, burn-in or market settings; `--unpaired` (console: **Compare unpaired**) compares them as two independent samples |
| A case's **Step through** in the console stops before the moment it names | clock steps are uneven (`bucket` jumps to 07:00 pre-market, then 09:30; `session` to the close); the console reads the clock after every step |
| The disk fills during builds | every clone and worktree has its own build directory of tens of gigabytes; share one `CARGO_TARGET_DIR` |

## 10. Known limitations, open defects and open questions

The list as of the closing pass ([wp-45](../plan/reports/wp-45.md), which has them by severity). Each is also on the [status board](../plan/progress.md#known-defects-and-where-they-are-tracked).

- **Null-market C2** (acceptance A13), closed 2026-12-20: the old condition (mean R after costs below 0 on 23–33 trades) failed by chance; the architect sized the check (80 seeds, power floor, three-standard-error conditions) and it passes: 383 trades, C2 z +0.38 ([13 §5](../13-testing-and-gates.md) rule 9).
- **Calibration** of `P(target)`: the held-out Brier score is 0.2463 against the base rate's 0.2497 (skill +0.014, one run of seeds 1001–1020, WP-47): better than the base rate, by a small margin. The regime filter's log loss is 1.340, below uniform (1.386) but above the climatology reference (1.222); its Brier score (0.769) is above uniform (0.75). On the hard market the day-type log loss is worse than uniform (1.91–2.09 against 1.609, development seeds).
- **Level correction** jumps by about +0.115 at 20 cases, when the pooled map takes over ([wp-47](../plan/reports/wp-47.md)).
- **Young playbooks** stay at zero size under Kelly sizing while their offset is untrusted (§9).
- **Two playbooks rarely trade**: `orb_long` and `vwap_pullback_long` made no trade in 400 exercise seed-sessions on development seeds; fifteen catalogue members have no case for that reason (`cases/uncovered.toml`).
- **No switch for playbook offsets**, so the "offsets on and off" ablation cannot be run from configuration.
- **The playbook offset shown in the console's plan trail** is the run's calibration report as it is now, not the offset in force when the plan was made.
- **`GET /backtests/sweeps/{id}`** answers 404 while running (409 was once intended); the console accepts both.
- **The compare refusal** names the CLI flag `--unpaired` also when the request came from the API or the console.
- **The `g` shortcuts** open Plans, Orders and Portfolio without the case filter that the rail applies.
- **A growing newest-first list** can show one row on two pages until the next refetch.
- **No console form** for `enable_only` or `reproduce`; the backtest form has no keep-events switch.
- **`rv_pace`** is `null` for stored runs; only the active run has the day's forecast.
- **`breakeven_at_r`** is not implemented (off by default).
- **`RegenData`** (the API's chart history of a stored run) still runs the whole warm-up, not the streamed one.
- **CLI output hashes** cannot be compared across two invocations: the run id comes from the wall clock. `artha reproduce` is the way to check reproduction.
- **The conditional entry model**'s full-session outcome row sits at the 8 ms budget line (not the default model).
- `session_open` takes about half of the kernel's time in a 200 × 60 backtest (about 54 ms per session).
- Owner decisions still open ([14 §Open questions](../14-roadmap.md#open-questions-for-the-owner)): bucket weights (marked illustrative), risk thresholds, overnight and pre-market, the short side, the tradable universe, the Phase 2 data vendor and broker. The architect's decisions not yet confirmed by the owner are listed on the [status board](../plan/progress.md#open-questions-for-the-owner): ADR 015–018, tick rounding, playbook offsets, the 22-day history, the burn-in default, the TypeScript console, the built-in paper broker, long-only with no overnight positions.
