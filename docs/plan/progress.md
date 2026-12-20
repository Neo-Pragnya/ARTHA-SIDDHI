# Progress — Phase 1 status board

The state of every work package of [work-packages.md](work-packages.md), with the commit that merged it, its tests and the one thing to know about it. Each row links to the package record in [reports/](reports/README.md). Nuances found while building are collected in [findings.md](findings.md).

First written by WP-43 (first pass) at `phase-1` c98a518, 2026-12-19, from the git history, the builders' and integrators' reports and logs (builder log), and the specification. Builders update their own row when they start, finish and merge (see `AGENTS.md`, "Documentation is part of the work").

## Where we are

All Rust crates of Phase 1 are built and merged into `phase-1`: the foundation, the nine wave 1 crates, the engine and the API with the `artha` binary. WP-32 (how calibration starts: shadow plans, burn-in, the exercise preset, sizing from the outcome distribution, fills on the tick) and WP-33 (what the console needs from the API) were merged together on 2026-12-20 (87d3624), and the documentation site (WP-41) after them (928c3f9). On `phase-1` `make check` passes with 479 tests (3 ignored), and `make determinism`, `make contracts` and `make docs-site` (0 broken links) pass. The binary serves the API on 127.0.0.1 and runs backtests. With the default rules a run now proposes plans after its five burn-in sessions: WP-32 measured 0.23 trades per reported session on 200 symbols. The `exercise` preset exists to exercise orders, fills and settlement whatever calibration concludes. One budget is not met: the memory of a run with 22 days of minute history (435–736 MB against 400 MB, [wp-32](reports/wp-32.md)). The console (eight screens) was adapted to the final API by WP-40 and merged into `phase-1` (847c569): `make gate` (check, web-check, contracts, determinism, e2e, docs-site) passes, and `make run` serves the built console and the API on 127.0.0.1:8787. Acceptance (WP-42) ran on 2026-12-20 on `phase-1`: A1–A8 and A10–A12 pass (A3 with 3 sessions; A6 after a fix to the kernel's debug fill check); A9 fails and is listed: stated `P(target)` does not beat the base rate on held-out seeds. The hand reconciliation of two exercise runs found no mismatch. See [wp-42](reports/wp-42.md) and the [debugging guide](../guides/debugging.md). WP-44 (null market, playbook offsets, streamed warm-up) and WP-47 (soft regime labels, burn-in 20 with a level correction, an optional entry-conditional outcome model) were merged into `phase-1` together (df163bf) by the WP-46a builder, with `make null-market` check 1 still failing on C2 ([wp-44](reports/wp-44.md), [wp-47](reports/wp-47.md)). WP-46a (the case library mechanism, 160 cases, the backtest methods and the row-1 abstention fix) was merged after it ([wp-46a](reports/wp-46a.md)); WP-46b (the example pages in [docs/examples](../examples/README.md) and the [backtesting guide](../guides/backtesting.md)) is committed on `wp/wp-46b` and awaits merge ([wp-46b](reports/wp-46b.md)); the console (46c) follows.

## How to read this page

- **State**: `planned` (not started), `running` (a builder is on it), `done` (finished on its branch, not merged), `merged` (in `phase-1`, or in `int/web` for console screens).
- **Merge commit**: the `--no-ff` merge that brought the branch in. A dash means not merged.
- **Tests**: what the package's own suite ran at merge (Rust: `cargo test -p <crate>`; console: Vitest and Playwright).
- Times are 2026-12-19, US Eastern (−05:00), from the commits.
- All results come from the synthetic market. Nothing here is a claim about real markets or returns.

## Wave 0 — foundations

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-00 | Rust workspace, `artha-core` contract types, stubs, Makefile, code map, CI | Claude Opus 5.5 | `wp/foundation` | merged | ac2b11a | core 55 (+1 ignored) | Every contract of docs/03 as Rust types; the `samples` feature failed clippy, which six later packages each patched | [wp-00](reports/wp-00.md) |
| WP-01 | Console foundation: tokens, kit, shell, eight lazy routes, fixture server | Claude Opus 5.5 | `wp/web-foundation` | done (base of `int/web`) | — | Vitest 100 (11 files); Playwright 11 | Initial bundle 127.56 kB gzip (budget 350 kB); types provisional until generated from OpenAPI | [wp-01](reports/wp-01.md) |

## Wave 1 — Rust crates

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-10 | `siddhi-features` | Claude Opus 5.5 | `wp/wp-10` | merged | 5aeb6e9 | 26 | Minute close for 200 symbols 18–19 µs (budget 150 µs) | [wp-10](reports/wp-10.md) |
| WP-11 | `artha-market` | Claude Opus 5.5 | `wp/wp-11` | merged | 8744ced | 37 (+2 ignored); 38 after I-1 | All statistical targets but one; Bull correlation 0.107 against 0.15–0.40 | [wp-11](reports/wp-11.md) |
| WP-12 | `siddhi-models` | Claude Opus 5.5 | `wp/wp-12` | merged | f8fb387 | 52 | Full-session outcome simulation 7.94 ms against 4 ms (accepted later) | [wp-12](reports/wp-12.md) |
| WP-13 | `artha-portfolio`, `artha-risk` | Claude Opus 5.5 | `wp/wp-13` | merged | b9a6bea | 29 + 15 | 27 risk checks; cash per share stricter than the spec so a reservation always fits | [wp-13](reports/wp-13.md) |
| WP-14 | `artha-exec` | Claude Opus 5.5 | `wp/wp-14` | merged | c98f685 | 38 | Conservative fill rules; fills were not rounded to the tick (fixed in WP-32) | [wp-14](reports/wp-14.md) |
| WP-15 | `artha-eval` | Claude Opus 5.5 | `wp/wp-15` | merged | 92720e7 | 43 | All 11 acceptance tests of docs/11 §9 | [wp-15](reports/wp-15.md) |
| WP-16 | `artha-store` | Claude Opus 5.5 | `wp/wp-16` | merged | feaf12f | 22 + 1 doctest | SQLite in WAL mode; one transaction per event batch | [wp-16](reports/wp-16.md) |
| WP-17 | `siddhi-patterns` | Claude Opus 5.5 | `wp/wp-17` | merged | fee0ac9 | 32 | Template bank, labeller, pump-risk score | [wp-17](reports/wp-17.md) |
| WP-18 | `artha-screener`, `artha-strategy` | Claude Opus 5.5 | `wp/wp-18` | merged | e7d792a | 12 + 28 | Six playbooks; no parameter renamed | [wp-18](reports/wp-18.md) |
| I-1 | Integration of wave 1 Rust | Claude Opus 5.5 | `phase-1` | merged | 5aeb6e9 … e7d792a, 032e782, 159ff31, 25fedc1 | `make check` 394 (+3 ignored) | Two different random-stream derivations unified in `artha_core::rng` | [integration-1](reports/integration-1.md) |

## Wave 1 — console screens (fixture server)

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-20 | Desk and Symbol | Claude Opus 5.5 | `wp/wp-20` | merged into `int/web` | 26eeea3 | Vitest 146; Playwright 27 | RV-pace pane is a browser estimate, not engine data | [wp-20](reports/wp-20.md) |
| WP-21 | Plans, Portfolio, Orders | Claude Opus 5.5 | `wp/wp-21` | merged into `int/web` | 3cb313f | Vitest 149; Playwright 47 | Plan trail shows all six sizing bounds and all 27 checks | [wp-21](reports/wp-21.md) |
| WP-22 | Evaluation, Lab, Settings | Claude Opus 5.5 | `wp/wp-22` | merged into `int/web` | 9939c8b | Vitest 137; Playwright 42 | Ratios gated below 30 trades; light "down" colour changed for contrast | [wp-22](reports/wp-22.md) |
| Console I | Integration of the screens | Claude Opus 5.5 | `int/web` | merged into `int/web` | 26eeea3, 3cb313f, 9939c8b; 37de9ba, cb48e7e, 71a1b36, 748d080 | Vitest 232 (21 files); Playwright 116 | One inspector, one no-run notice; 15 API needs listed (decided in WP-33) | [console-integration](reports/console-integration.md) |

## Wave 2 — engine and API

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-30 | `artha-engine` | Claude Opus 5.5 | `wp/wp-30` | merged | 746fc15 | 12 | Deterministic kernel of eleven stages; default rules give 0 plans | [wp-30](reports/wp-30.md) |
| WP-31 | `artha-api`, `artha` binary | Claude Opus 5.5 | `wp/wp-31` | merged | 1223133 | api 14 (+1 ignored), binary 7 | 46 paths, WebSocket hub, OpenAPI, CLI; start-up 0.82 s | [wp-31](reports/wp-31.md) |
| I-2 | Integration of wave 2 | Claude Opus 5.5 | `phase-1` | merged | 746fc15, 1223133, cd8650d | `make check` 427 (+3 ignored) | Budgets met; only the forced-trend smoke run trades (2 trades) | [integration-2](reports/integration-2.md) |

## Wave 2b — follow-ups after the engine

Specified in [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md) (c52c1c5, extended by 0ebd13d).

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-32 | How calibration starts: shadow plans, burn-in, exercise preset, sizing from the outcome distribution, fills on the tick, open items of I-1 | Claude Opus 5.5 | `wp/wp-32` | merged (with WP-33) | 87d3624 | `make check`, `make determinism`, `make contracts` green | Default rules now trade: 0.23 trades per reported session over 5 seeds × 60 sessions (200 symbols); 22-day memory 435–736 MB is over the 400 MB budget | [wp-32](reports/wp-32.md) |
| WP-33 | What the console needs from the API (15 decided items) | Claude Opus 5.5 | `wp/wp-33` | merged | 87d3624 | 17 API tests in `tests/console.rs` plus unit tests; `phase-1` `make check` 479 passed, 3 ignored | Items 1–14 built, item 15 refused as decided; `ticker` on every item; loss checks are positive fractions; WebSocket channels unchanged | [wp-33](reports/wp-33.md) |

## Wave 3 — console on the real API, documentation, acceptance

| ID | What | Model | Branch | State | Merge commit | Tests | Headline | Record |
|---|---|---|---|---|---|---|---|---|
| WP-40 (first pass) | Console against the real server, generated types | Claude Opus 5.5 | `int/web` | done (in the second pass's merge) | 847c569 | see second pass | Generated types, real-server Playwright project | [wp-40](reports/wp-40.md) |
| WP-41 | Documentation site and guides | Claude Opus 5.5 | `wp/wp-41` | merged | 928c3f9 | `make docs-site` on `phase-1`: 66 pages, 6,354 links, 0 broken | Guides corrected after the merge (3ea3d5d): shadow plans, burn-in, the exercise preset and the CLI flags as built | [wp-41](reports/wp-41.md) |
| WP-33 | (see wave 2b) | | | merged | 87d3624 | | | |
| WP-40 (second pass) | Console adapted to WP-32 and WP-33; `int/web` merged into `phase-1` | Claude Opus 5.5 | `int/web` | merged | 847c569 | Vitest 250; Playwright 142 under `make e2e` (118 fixture, 24 real); `make gate` green | Shadow plans, burn-in, exercise mark and notice in the console; real e2e on a default run and an exercise run with axe in both themes; initial load 137.7 kB gzip of 350 | [wp-40](reports/wp-40.md) |
| WP-42 | Acceptance A1–A12, defect fixes, `docs/guides/debugging.md` | Claude Opus 5.5 | `phase-1` | done (local commits) | 5b627f2 … | `make gate` green (counts in the report) | 11 of 12 acceptance items pass; A9 (calibration on held-out seeds) fails and is listed | [wp-42](reports/wp-42.md) |
| WP-43 | This development record | Claude Opus 5.5 | `wp/wp-43` | running | — | — | First pass: records of every package to date, this board, findings | — |
| WP-44 | Null market (`drift_scale`, market presets, A13, `make null-market`), playbook offsets in calibration, streamed warm-up | Claude Opus 5.5 | `wp/wp-44` | done (local commits, not merged: `make null-market` check 1 fails on C2) | — (e927f05, d8aaad7, 2b9c1db + docs) | `make check` 494 passed, 8 ignored; determinism 6 + 2; Vitest 252; `make market-stats` pass | Shadow timeout exited at the close instead of the bid (fixed); null-market exercise R after costs +0.18 on 23 trades (C2 fails, C1 and C3 pass); one 200 × 60 worker 407 → 195 MB | [wp-44](reports/wp-44.md) |
| WP-47 | Probabilities that hold on held-out seeds: soft regime labels and the climatology reference (Part 3), burn-in 20 and the level correction (Part 1), the entry-conditional outcome model and its adoption rule (Part 2); carries WP-44 | Claude Opus 5.5 | `wp/wp-47` | merged into `phase-1` (df163bf, by the WP-46a builder) with `make null-market` check 1 still failing on C2 | — (98d0e0c WP-44 merge, 8ce59d0, c0397ae, 7ba3a9b, 672fa21 + docs) | held-out 1001–1020: A9 Brier 0.2463 against 0.2497 (pass); A8 accuracy 0.445, day-type log loss 1.16–1.27 (pass), regime log loss 1.340 < 1.386 uniform | `immediate` stays the default entry model (conditional not lower on the hard market); burn-in 20 × 200 in 1.75 s | [wp-47](reports/wp-47.md) |
| WP-46a | Case library mechanism, market scripts, backtest methods (`--set`, `--sweep`, `--strategies`, `compare`, `reproduce`), the WP-47 API items, 160 cases; row-1 abstention fix | Claude Opus 5.5 | `wp/wp-46a` | merged into `phase-1` | 29dfe10 … a57a873 + docs; merge on `phase-1` | `make cases`: 160 of 160 pass, catalogue 211 of 226 covered and 15 excused with a reason; `make check` green | 160 cases in 3.0 s wall (31 workers), every case under 2 s | [wp-46a](reports/wp-46a.md) |
| WP-46b | Example pages (`docs/examples/`: README, catalogue, 15 group pages generated by `artha case doc` from real runs, 77 path charts) and the backtesting guide; `make case-docs`, `make case-docs-check`; parallel `case doc`, orphan check | Claude Opus 5.5 | `wp/wp-46b` | committed, not merged (the closing builder merges) | — | `make check` 547 passed / 8 ignored; `make cases` 160/160 and `case doc --check` 0 stale of 93; `example_pages.rs` 3; `make docs-site` 93 pages, 0 broken links, 0 missing anchors | Fixed the 160 missing catalogue anchors and the fill-bar offset in the generator; Kelly on/off identical on 20 default seeds; orb_long and vwap_pullback_long make no trade in natural exercise runs | [wp-46b](reports/wp-46b.md) |
| WP-46c | Console for the case library: Lab › Examples (list, case page, Run, Step through, CASE mark), overrides, sweeps and paired comparison, paging with `offset`/`meta.total`, market presets and the NULL notice, calibration facts and `p_entry`, the no-run gate for `/runs/current` | Claude Opus 5.5 | `wp/wp-46c` | built, committed, not merged | see `git log phase-1..wp/wp-46c` | `make web-check`: Vitest 290; `make e2e`: 159 passed (130 fixtures + 29 real); `make contracts`, `make docs-site` (0 broken links) pass | initial load 139.48 kB gzip (budget 350 kB); Lab chunk 24.95 kB gzip | [wp-46c](reports/wp-46c.md) |

## Timeline

From the commit dates on 2026-12-19 (−05:00).

| Time | Event |
|---|---|
| 18:12 | Specification set committed (370aa0c); amended 18:27 (53fe15c) |
| 18:19–18:54 | WP-01 console foundation (8 commits) |
| 18:27–18:38 | WP-00 Rust foundation; merged at 18:38 (ac2b11a) |
| 18:46–19:08 | Wave 1 Rust crates WP-10 … WP-18 built in parallel |
| 19:08–19:33 | Console screens WP-20, WP-21, WP-22 built in parallel |
| 19:09–19:23 | First integration (I-1): nine merges, lock file, reconcile, doc comments |
| 19:34–20:25 | Console integration on `int/web` |
| 19:51–20:03 | WP-30 engine |
| 20:33 | WP-32 and WP-33 specified (c52c1c5) |
| 20:47 | WP-41 documentation site (2 commits, not merged) |
| 20:52–21:16 | WP-31 API and binary (14 commits) |
| 21:17–21:33 | Second integration (I-2): merges 746fc15, 1223133; readings cd8650d |
| 21:36 | WP-32 extended with sizing, fills on the tick and the I-2 open items (0ebd13d) |
| 21:38 | `phase-1` merged into `int/web` (39cf6c4) for WP-40 |
| 21:50–23:28 | WP-32 commits on `wp/wp-32` (9508543 … 8cf215f) |
| 21:51–22:16 | WP-40 first-pass commits on `int/web` (7f9dbef, bba46fd, ebec438) |
| 23:25 | Documentation rule added to `AGENTS.md` (c98a518): this board, the records and the findings log |
| 12-20 | WP-33 built on `wp/wp-33`; WP-33 (with WP-32) merged into `phase-1` (87d3624), then WP-41 (928c3f9); guides corrected (3ea3d5d); smoke run in release |
| 12-20 | WP-47 (with WP-44) merged into `phase-1` (df163bf) with null-market C2 open; WP-46a built on `wp/wp-46a` and merged |
| 12-20 | WP-46c built on `wp/wp-46c` (console for the case library and methods), not merged |

## What changed in the design while building

Each is recorded in [contract-changes.md](contract-changes.md) (20 rows at c98a518) or in the follow-up specification.

1. **Random streams moved into core.** Two derivations existed (tag as `u32` in the market, tag as a string in the models). The market's byte layout became `artha_core::rng` with fixed tag numbers; market output did not change (golden digest).
2. **`ScreenerConfig` moved into core** and into `RunConfig`, so it enters `config_hash`; `config/screener.toml` added.
3. **New core fields**: `TruthReport.day_type_first_confident`, `SizingBound::Slots`.
4. **`artha-api` may use `artha-market` at run time** to regenerate a stored run's bars (docs/02 §2 exception, cd8650d).
5. **API deviations accepted** (docs/04 §11): extra WebSocket frame types, snapshot on subscribe, `pong` and `heartbeat`, clock `status`, `stop` giving `interrupted`, malformed input with the error envelope, the remote-bind token, the backtest `config_hash` with `seed = 0`, `truth_revealed` in memory.
6. **How calibration starts** (WP-32, decided, not merged): shadow plans (ADR 015), five burn-in sessions, an `exercise` preset (`min_edge_r = -1`, `kelly_enabled = false`, `risk_per_trade = 0.0025`), Kelly f* = `exp_r_net_lo / r2_net_lo` (ADR 016), `SizingBound::MinNotional`, fills rounded adversely to the tick.
7. **Market model**: Bull correlation fixed in the generator rather than the target, with a `MARKET_MODEL_VERSION` bump; `intraday_history_days = 22` (WP-32, not merged).
8. **Outcome simulation 7.94 ms for a full session accepted**: the scan budget binds and is met.
9. **The console's API needs** (15 items) decided in WP-33; one refused (calibration status for regime probabilities, which are a filtered posterior).
10. **Documentation made part of "done"** for every package (c98a518).

## True totals at c98a518

| Measure | Value | Source |
|---|---|---|
| Rust crates | 14 under `crates/`, plus the binary `bins/artha` | repository tree |
| Rust tests, `make check` | **427 passed, 0 failed, 3 ignored** | I-2 log |
| by crate | core 58 (+1 ignored), market 38 (+2 ignored), models 52, eval 43, exec 38, patterns 32, portfolio 29, strategy 28, features 26, store 22 + 1 doctest, risk 15, screener 12, engine 12, api 14, binary 7 | I-2 log |
| `make determinism` | engine 6 (5.46 s release), api 2 | I-2 |
| Console tests (on `int/web` at the console integration) | Vitest 232 in 21 files; Playwright 116 | console integration |
| Console initial bundle | 128.7 kB gzip + 7.6 kB CSS (budget 350 kB) | console integration |
| OpenAPI | 46 paths, 52 operations, 193 schemas (`web/openapi.json`) | WP-31 |
| Markdown pages under `docs/` | 33 before this record (38 on `wp/wp-41` with the guides) | repository tree |
| Decision records indexed | 14 (ADR 015 and 016 are named by WP-32 but not in the index at c98a518) | `docs/adr/README.md` |

Benchmarks against the budgets of docs/02 §10 (I-2, release):

| Path | Measured | Budget |
|---|---|---|
| Minute close, features, 200 symbols | 33.8 µs | 150 µs |
| Minute close with a scan | 0.685 ms | 5 ms |
| Backtest 200 × 60, one thread | 10.7 s | 20 s |
| One generated session, 200 symbols | 11.8 ms | 40 ms |
| Memory, 200 × 60 backtest | 338 MB max resident | 400 MB |
| REST portfolio / screener / metrics | 0.6 / 1.3 / 0.4 ms | 20 ms |
| Server start-up | 0.82 s | 3 s |
| WebSocket p99, console first paint | not measured | |

## Open questions for the owner

From [docs/14](../14-roadmap.md):

1. Bucket weights: the source weights sum to 110 %; the build uses normalised fractions marked illustrative (ADR 009 open).
2. Risk thresholds: which defaults of docs/09 §6 should change before results are read seriously?
3. Overnight and pre-market: wanted in Phase 2, under which limits?
4. Short side: simulated shorting, with what borrow assumptions?
5. Universe: keep micro and nano caps out of the tradable set permanently?
6. Data vendor and broker for Phase 2.

From the package records:

7. The decisions in [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md) were taken by the architect while building (shadow plans, burn-in, the exercise preset, sizing, tick rounding, the Bull fix, 22 history days, accepting 7.94 ms, the 15 API items). They are not yet confirmed by the owner.
8. With the default configuration a fresh run trades nothing until calibration has data. Whether WP-32's burn-in makes the default configuration trade is for WP-32 to report; the follow-up says not to tune thresholds to force trades.

## Known defects and where they are tracked

| Defect | Where found | Tracked in |
|---|---|---|
| Default rules propose no plan | [WP-30](reports/wp-30.md), [I-2](reports/integration-2.md) | WP-32: fixed, merged in 87d3624 (0.23 trades per reported session) |
| Edge rule and Kelly sizing disagree; `binding = zero` hides an exhausted bucket | I-2 | WP-32 (ADR 016, `MinNotional`) |
| Fill prices off the tick; ledger rounds to the tick | I-2 | WP-32: fixed, merged in 87d3624 (wave 3 smoke run: every fill on the tick) |
| `daily_loss_limit` negative while drawdown limit positive | I-2 | WP-33 item 9: fixed, merged in 87d3624 |
| Memory of a 22-day run 435–736 MB against the 400 MB budget | [WP-32](reports/wp-32.md) | WP-44: fixed on `wp/wp-44` (one 200 × 60 worker peaks at 195 MB footprint, 279 MB resident) |
| `rv_pace` is null for stored runs (only the active run has the day's forecast) | [WP-33](reports/wp-33.md) | open |
| Console on `int/web` reads the shapes from before WP-33 (`top_pattern_p`, items without `ticker`) | [WP-33](reports/wp-33.md) | WP-40 second pass: fixed, merged in 847c569 |
| Bull correlation 0.107 against 0.15–0.40 | WP-11, I-1 | WP-32 Part 6 |
| `rv_m` needs 22 sessions of minute history; market kept 10 | I-1 | WP-32 Part 6 |
| `make e2e` exits 2 on `phase-1` (no `web/package.json`) | WP-31, I-2 | WP-40: fixed, `make e2e` passes on `phase-1` (142 tests) |
| Metrics per step, not per stage | WP-31 | WP-42: fixed (`/metrics` `stages`, `artha backtest --timing`) |
| WebSocket p99 and console paint not measured | I-2 | WP-42: measured (step → bar frame p99 10.17 ms including HTTP; 60 fps at 600×) |
| `breakeven_at_r` not implemented (off by default) | [WP-30](reports/wp-30.md) | not tracked |
| Deferred: `LedgerEntry` intent field, risk code for a non-reducing exit, below-VWAP counter feature | I-1 | not tracked |
| Inspector cannot be resized | WP-21 | WP-42: fixed |
| RV-pace pane is a browser estimate; volume not coloured by RVOL | WP-20 | RV pace: WP-40 uses the engine series (fixed); volume colour not tracked |
| Fixture cancel and close routes change nothing | WP-21 | not tracked (fixture only) |
| Enter on an order while its panel loads leaves focus behind | WP-21 | not tracked |
| With one session the Evaluation daily-results bar fills its panel | [WP-22](reports/wp-22.md), console integration | WP-40 reads `every=day`; WP-42: bars at most 1/16 of the panel, centred (fixed) |
| Guides state commands not yet run against the binary | WP-41 | WP-42: every command run; guides corrected |
| Console lists stop at the 500-row page (abstentions of multi-session runs); the console says so but cannot page | [WP-40](reports/wp-40.md) | WP-46a: the API pages (`offset`, `meta.total`); the console's paging is WP-46c; WP-46c: the console pages (Load more, footers count against the total), on `wp/wp-46c` |
| Desk inspector cuts "calibrated n=…" of pattern probabilities at 1440 px | [WP-40](reports/wp-40.md) | WP-42: fixed |
| Across-seed expectancy and Sharpe are 0 instead of null when every seed is below the gate | [WP-40](reports/wp-40.md) | WP-42: fixed (`null`) |
| `truth_revealed` lost on restart | I-2 reading, [WP-42](reports/wp-42.md) | WP-42: fixed (stored) |
| Debug fill check stopped a legitimate gap fill of a triggered stop | WP-42 (A6) | WP-42: fixed |
| Stated `P(target)` worse than the base rate on held-out seeds (A9) | WP-42 | WP-47: held-out Brier 0.2463 against 0.2497 (skill +0.014), on `wp/wp-47`, not merged |
| Peak memory over the 400 MB budget on a 200-symbol run | WP-42 | WP-44: fixed (streamed warm-up; 195 MB per worker), on `wp/wp-44` |
| Shadow timeout exited at the close, not the bid | WP-44 (null market) | WP-44: fixed, on `wp/wp-44` |
| Null-market check 1, C2: exercise-preset mean R after costs +0.18 on 23 trades (seeds 1–10) | [WP-44](reports/wp-44.md) | open: sample below the 30-trade floor; spec question. WP-47: +0.214 on 33 trades (90 % interval −0.149 to +0.567); defect hunt found none ([wp-47](reports/wp-47.md)) |
| Regime filter overconfident (log loss 5.9 against 1.39 uniform) | WP-42 (A8) | WP-47: soft labels and a floor, held-out log loss 1.340 (uniform 1.386); still above climatology (1.222) and Brier above uniform: open, on `wp/wp-47` |
| `artha backtest --keep-events` specified but missing | WP-42 | WP-42: fixed |
| Day-type log loss on the hard market worse than uniform (1.91–2.09 against 1.609, seeds 1–20) | [WP-47](reports/wp-47.md) | open |
| Conditional entry model's full-session outcome row at the 8 ms budget line (7.78–8.29 ms over five runs; not the default) | [WP-47](reports/wp-47.md) | open |
| Row 1 of the common rules (NotWarm, StaleData, Halted) never emitted | [WP-46a](reports/wp-46a.md) (case library) | WP-46a: fixed |
| Case matcher could not reach evidence keys containing dots; 35 expectations held vacuously | [WP-46a](reports/wp-46a.md) | WP-46a: fixed, cases regenerated |
| Fifteen catalogue members (vwap_pullback outcomes, three invalidated outcomes, range_revert time stop, seven conditions) have no case | [WP-46a](reports/wp-46a.md) | open: listed with reasons in `cases/uncovered.toml` |
| `GET /backtests/sweeps/{id}` answers 404 while running, docs/04 says 409 | [WP-46c](reports/wp-46c.md) | open (console accepts both) |
| `GET /config/keys` has `meta.total` null | [WP-46c](reports/wp-46c.md) | open |
| Case filter applied by the rail but not by the `g` shortcuts | [WP-46c](reports/wp-46c.md) | open |
