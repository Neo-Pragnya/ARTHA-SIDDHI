# WP-46a — Case library and backtest methods (mechanism and cases)

Package record. Specification: [wp-46-case-library.md](../wp-46-case-library.md), except the example pages and the backtesting guide (46b) and the console (46c); plus the WP-47 API items (offset and total on every list, `keep_events`). All results are on the synthetic market: they are statements about the code and the generator, not about any real market, and nothing here is a claim about returns.

## Goal

The owner asked for a detailed, runnable example of every case. WP-46a builds the mechanism (case files, rows, matcher, runner, catalogue, commands, routes), the market scripts the cases need, the backtest methods (`--set`, `--sweep`, `--strategies`, `artha compare`, `artha reproduce`), and the cases themselves, one per catalogue member, with a completeness test. A product defect exposed by a case is fixed with a test.

## What was built

| Area | Files | What |
|---|---|---|
| Market scripts | `crates/artha-market/src/scripted.rs`, `scripts.rs`, `artha-core/src/config/market.rs` | `path` (piecewise-linear price line, noise in [0, 1], volume line, optional start relative to the previous close), `halt`, `spread`, `volume`, `stale` (bars withheld). Each changes one symbol-day; every other symbol is bit-identical. Scripted truth rows say `scripted` ([05 §9](../../05-mock-market.md)) |
| Case mechanism | `crates/artha-api/src/cases/{file,rows,matcher,runner,unit,catalogue,doc}.rs`, `bins/artha/src/case_cmd.rs` | The case file and loader, 24 row kinds, the matcher, the runner on `PaperSession` with scheduled commands, six unit cases, the catalogue and its completeness check with `cases/uncovered.toml`, the generated example-page blocks, `artha case list|run|check|doc|bless` ([11 §10](../../11-evaluation-and-backtest.md)) |
| Methods | `crates/artha-api/src/methods.rs`, `backtest.rs`, `crates/artha-eval/src/compare.rs`, `bins/artha/src/main.rs` | `--set` by dotted key with near-match errors, `--sweep` grids (≤ 64 points, every point a trial), `--strategies`, `artha compare` (paired by seed, 90 % bootstrap interval), `artha reproduce` ([11 §8.1](../../11-evaluation-and-backtest.md)) |
| API | `crates/artha-api/src/routes/{cases,backtests,config}.rs`, `artha-store` list queries | `offset` and `meta.total` on every list; `keep_events`, `set`, `enable_only`, `sweep` on `POST /backtests`; `GET /backtests/compare`, `GET /backtests/sweeps/{id}`, `GET /config/keys`; `GET /cases`, `GET /cases/{id}`, `POST /cases/{id}/run` ([04 §8a](../../04-api.md)) |
| Product fix | `crates/artha-engine/src/stages/propose.rs`, `crates/artha-strategy/src/rules.rs` | Row 1 of [08 §3](../../08-strategies-and-plans.md) is now emitted for ineligible candidates ([findings](../findings.md) 140) |
| Cases | `cases/<group>/<id>.toml`, `.hash`, `cases/uncovered.toml` | 160 cases in 15 groups (table below) |

Cases per group, from `artha case check` (all pass with their stored hashes):

| Group | Cases | Group | Cases |
|---|---|---|---|
| abstain | 10 | market | 11 |
| allocation | 5 | order | 8 |
| calibration | 3 | playbook | 50 |
| evaluation | 5 | risk | 27 |
| fill | 14 | rules | 4 |
| ledger | 5 | shadow | 4 |
| limits | 4 | sizing | 9 |
| | | time | 1 |

Six are unit cases: `risk.environment_refused`, `risk.duplicate_intent`, `fill.same_bar`, `sizing.zero`, `calibration.playbook_offset`, `evaluation.deflated_sharpe_sweep`.

## Public surface

- CLI: `artha case list [--group] [--json]`, `artha case run <id|path> [--json] [--keep] [--dump KIND [--symbol N] [--control]]`, `artha case check [--group] [--workers] [--no-catalogue]`, `artha case doc [--root] [--check]`, `artha case bless <ids…>|--all`; `artha backtest … --set K=V --sweep K=V1,V2 --strategies a,b --keep-events`; `artha compare A B [--unpaired] [--json]`; `artha reproduce <report_id>`; global `--cases <dir>`.
- Rust: `artha_api::cases::{CaseFile, RunSpec, Expect, load_dir, execute, run_case, run_all, catalogue::{members, check, check_with, load_excuses, is_enum_member, Excuse, Completeness}, unit::REGISTRY}`, `artha_api::methods::*`, `artha_api::backtest::{run_sweep, compare_reports, reproduce}`, `artha_eval::compare`, `artha_strategy::data_rejection`.
- Routes and JSON shapes: [04 §8a](../../04-api.md).

## Behaviour and nuances

- A case's burn-in defaults to 0; `[control]` merges over `[run]` key by key, and a scalar or array replaces, so a control that restores a default states it.
- Expectations match rows, not raw events: rows add joins (strategy, role, order kind, statuses) and time fields. The expectation's `kind` names the row kind, so order, fill and ledger rows repeat their own `kind` as `order_kind` or `ledger_kind`. `at` is reserved. Keys may contain dots (evidence keys).
- Hashes: a case fails when its output hash differs from the stored one, even if its expectations hold.
- The bucket envelope's `used` never decreases within a session; manual orders go through the gate and then the broker's validation; fills are clamped inside the bar; noiseless path bars are tick-rounded and open about one tick from the previous close.
- `quality.stale` is set only on the bar after a gap; a StaleData abstention needs the gap to end on the bar before a scan.
- More nuances: [findings](../findings.md) 140–151.

## Deviations

All in [contract-changes.md](../contract-changes.md) (WP-46a rows): the API additions; scripts tagged `type`, no `early_close` script (calendar early closes); the expectation kinds as built; case burn-in 0 and the control merge; the completeness reading with `cases/uncovered.toml`; the time-stop reading for `range_break_long` and `power_hour_long`; the row-1 product change; the case types in `artha-api`.

## Tests

- `crates/artha-api/tests/library.rs`: every enum member has a case; every member has a case or a valid excuse; every `covers` tag is a member; every `shows` link names an existing page and heading (GitHub slug rules).
- `crates/artha-api/src/cases/*` unit tests: matcher operators, dotted lookup including keys with dots, excuse rules, page splicing.
- `crates/artha-api/tests/methods.rs`: `--set` by dotted path (changes the hash), unknown keys with near matches, `--strategies`, market preset with sets, sweep trials and paired compare. `methods.rs` unit tests: parsing, grids, settable array fields by id, near-match ranking.
- `crates/artha-api/tests/rest.rs`: the case routes, offset and total, the new backtest fields.
- `crates/artha-store/tests/pagination.rs`: offset and total of the store's list queries.
- `crates/artha-eval` compare tests: paired differences and interval, unpaired, one seed.
- `crates/artha-market/tests/scripted.rs`: noiseless path closes on the line and other symbols unchanged, noise, halt, spread and volume, stale window, refused scripts, JSON round trip.
- `crates/artha-strategy`: `data_rejection_names_the_first_data_reason`. `crates/artha-engine/tests/additive.rs` reproduces its three pins exactly after removing the row-1 events.
- `make cases`: the 160 cases.

## Commands run and real results

```text
$ artha case check
group     abstain      10/10   … (every group n/n)
total     160 cases, 160 passed, 0 failed, 3.0 s wall (31 workers)
catalogue 211 of 226 members covered, 15 excused with a reason (uncovered.toml), 0 uncovered, 0 unknown tags, 0 bad excuses

$ artha case check --no-catalogue --workers 1
total     160 cases, 160 passed, 0 failed, 48.4 s wall (1 workers)      (slowest case 0.86 s: shadow.cooldown)

$ artha backtest --seeds 1..4 --sessions 3 --universe 30 --preset exercise --burn-in-sessions 0 --set policy.max_open_postions=1
artha: unknown key policy.max_open_postions; did you mean policy.max_open_positions, policy.max_open_risk?

$ artha compare bt_diuucctqwah7 bt_diuucdfq2ah7          (max_open_positions 1 against the default)
trades … mean difference -0.500000, 90 % interval -1.500000 to +0.000000 (n = 4)

$ artha reproduce bt_diuucctqwah7
4 of 4 seeds reproduced exactly
```

Required checks in the worktree, at a57a873 plus the documentation:

| Check | Result |
|---|---|
| `make check` | pass: fmt, clippy `-D warnings`, 542 tests passed, 0 failed, 8 ignored, code map current |
| `make cases` | pass: 160 of 160, catalogue 211 covered + 15 excused, 0 uncovered |
| `make determinism` | pass: engine 6, API 2 |
| `make contracts` | pass: `web/openapi.json` and the TS schema current |
| `make web-check` | pass: 23 files, 252 tests |
| `make docs-site` | pass: 74 pages, 7,812 internal links, 0 broken, 0 missing anchors |

The same checks after the merge into `phase-1` are in [progress.md](../progress.md) and the workbench hand-off.

## Measurements

- Library: 160 cases, 2.9–3.0 s wall on 31 workers and 48.4 s on one worker (slowest 0.86 s alone); slowest cases under contention 1.36 s (`evaluation.expectancy_interval`) and 1.20 s (`calibration.interval_narrowing`), both under the 2 s rule. Two earlier versions broke the rule (3.9 s and 3.0 s: a 150-symbol run with 20 burn-in sessions, and a 20-session natural run) and were rewritten: the expectancy case now uses a known set of 30 scripted trades (expectancy 0.1651 R, interval 0.132 to 0.198), the narrowing case lowers `cal_min_cases` to 5 and `cal_full_cases` to 60 (interval 0.372–0.856 at 27 cases, 0.452–0.830 at 33).
- Case discovery: natural backtests of dev seeds 1–40 (both presets, 6 sessions, 20 symbols: 480 sessions), natural scans of dev seeds 1–40 with `range_revert_long` enabled, and at least 400 random scripted paths per playbook family on dev seed 7. No held-out seed was used.

## Not done

- 46b (example pages, backtesting guide) and 46c (console) parts. `make cases` runs `artha case doc --check` only once `docs/examples/` exists.
- Fifteen non-enum catalogue members have no case; each is in `cases/uncovered.toml` with its reason ([findings](../findings.md) 150).

## Open questions

1. Should `range_break_long` and `power_hour_long` get a `time_stop_min`, or is flat_by their intended time stop?
2. `AbstainCode::OutsideBucket` and `ExitReason::BucketEnd` are never produced. Keep them in the frozen enums?
3. Should invalidation be checked before the stop can be reached (it currently never fires for three playbooks in the searches)?

## Who built it

Claude Opus 5.5, branch `wp/wp-46a` (worktree `wt/wp-46a`) off `phase-1` at df163bf (the WP-47/WP-44 merge, made by this builder with null-market C2 still open), 2026-12-20. Commits: 29dfe10 scripts, 9f51a1b case mechanism, 9d3f47b methods, 567b9ea API, e7fe241 store paging test, 951195e risk/fill/playbook cases, 80d8a7c order/ledger/limits/sizing cases, a57a873 row-1 fix and the remaining cases, then the documentation commit.
