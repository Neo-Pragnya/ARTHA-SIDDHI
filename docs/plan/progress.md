# Progress — Phase 1 status board

The state of every work package of [work-packages.md](work-packages.md), with the commit that merged it, its tests and the one thing to know about it. Each row links to the package record in [reports/](reports/README.md). Nuances found while building are collected in [findings.md](findings.md).

First written by WP-43 (first pass) at `phase-1` c98a518, 2026-12-19, from the git history, the builders' and integrators' reports and logs (builder log), and the specification. Builders update their own row when they start, finish and merge (see `AGENTS.md`, "Documentation is part of the work").

## Where we are

Phase 1 is built and every work package is merged into `phase-1` (the closing pass, WP-45, merged WP-46b and WP-46c on 2026-12-20). The Rust workspace (14 crates and the `artha` binary), the console (eight screens plus Lab's Examples, sweeps and paired comparison), the case library (160 cases, one per rule, each a test and a worked page in [docs/examples](../examples/README.md)), the documentation site and the guides are in the tree. `make gate` (check, cases, web-check, contracts, determinism, e2e, docs-site) passes; the counts and the clean-clone run are in [wp-45](reports/wp-45.md) and in the totals below. Acceptance A1–A14 pass. A13 failed until 2026-12-20 on check 1's C2 (mean R after costs below 0: +0.214 R on 33 trades), a point-estimate condition on too few trades; the architect sized the check ([amendment](wp-44-45-after-acceptance.md#amendment-to-part-1-of-wp-44--the-size-of-the-null-market-check-architect-2026-12-20)) and on seeds 1–80 it passes: 383 trades, 1,546 entered cases, C1 z +0.34, C2 z +0.38, C3 z +0.71, check 2 pass. It is open for the architect, not hidden by moving a bound. A9 passes since WP-47 (held-out Brier 0.2463 against the base rate's 0.2497). Memory is within budget since WP-44 (one 200-symbol worker about 195 MB). The open defects are listed at the end of this page and in the [debugging guide](../guides/debugging.md#10-known-limitations-open-defects-and-open-questions); the decisions the owner has not yet confirmed are under "Open questions for the owner".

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
| WP-42 | Acceptance A1–A12, defect fixes, `docs/guides/debugging.md` | Claude Opus 5.5 | `phase-1` | merged (committed on `phase-1` directly) | 5b627f2 … f71682c | `make gate` green: 482 Rust passed / 4 ignored, Vitest 252, Playwright 143, docs-site 70 pages | 11 of 12 acceptance items passed; A9 failed then (it passes since WP-47) | [wp-42](reports/wp-42.md) |
| WP-43 | The development record, first pass: records of waves 0–2, this board, the findings log | Claude Opus 5.5 | `wp/wp-43` | merged | 6028b15 | docs only | 23 records and pages, findings 1–100; its own record was written by WP-45 | [wp-43](reports/wp-43.md) |
| WP-44 | Null market (`drift_scale`, market presets, A13, `make null-market`), playbook offsets in calibration, streamed warm-up | Claude Opus 5.5 | `wp/wp-44` | merged with WP-47 (df163bf), `make null-market` check 1 still failing on C2 | df163bf (e927f05, d8aaad7, 2b9c1db, d4a283d) | `make check` 494 passed, 8 ignored; determinism 6 + 2; Vitest 252; `make market-stats` pass | Shadow timeout exited at the close instead of the bid (fixed); null-market exercise R after costs +0.18 on 23 trades (C2 fails, C1 and C3 pass); one 200 × 60 worker 407 → 195 MB | [wp-44](reports/wp-44.md) |
| WP-47 | Probabilities that hold on held-out seeds: soft regime labels and the climatology reference (Part 3), burn-in 20 and the level correction (Part 1), the entry-conditional outcome model and its adoption rule (Part 2); carries WP-44 | Claude Opus 5.5 | `wp/wp-47` | merged into `phase-1` (df163bf, by the WP-46a builder) with `make null-market` check 1 still failing on C2 | — (98d0e0c WP-44 merge, 8ce59d0, c0397ae, 7ba3a9b, 672fa21 + docs) | held-out 1001–1020: A9 Brier 0.2463 against 0.2497 (pass); A8 accuracy 0.445, day-type log loss 1.16–1.27 (pass), regime log loss 1.340 < 1.386 uniform | `immediate` stays the default entry model (conditional not lower on the hard market); burn-in 20 × 200 in 1.75 s | [wp-47](reports/wp-47.md) |
| WP-46a | Case library mechanism, market scripts, backtest methods (`--set`, `--sweep`, `--strategies`, `compare`, `reproduce`), the WP-47 API items, 160 cases; row-1 abstention fix | Claude Opus 5.5 | `wp/wp-46a` | merged into `phase-1` | 29dfe10 … a57a873 + docs; merge on `phase-1` | `make cases`: 160 of 160 pass, catalogue 211 of 226 covered and 15 excused with a reason; `make check` green | 160 cases in 3.0 s wall (31 workers), every case under 2 s | [wp-46a](reports/wp-46a.md) |
| WP-46b | Example pages (`docs/examples/`: README, catalogue, 15 group pages generated by `artha case doc` from real runs, 77 path charts) and the backtesting guide; `make case-docs`, `make case-docs-check`; parallel `case doc`, orphan check | Claude Opus 5.5 | `wp/wp-46b` | merged | fdc5933 (b5f37cf … 2f0d8be) | `make check` 547 passed / 8 ignored; `make cases` 160/160 and `case doc --check` 0 stale of 93; `example_pages.rs` 3; `make docs-site` 93 pages, 0 broken links, 0 missing anchors | Fixed the 160 missing catalogue anchors and the fill-bar offset in the generator; Kelly on/off identical on 20 default seeds; orb_long and vwap_pullback_long make no trade in natural exercise runs | [wp-46b](reports/wp-46b.md) |
| WP-46c | Console for the case library: Lab › Examples (list, case page, Run, Step through, CASE mark), overrides, sweeps and paired comparison, paging with `offset`/`meta.total`, market presets and the NULL notice, calibration facts and `p_entry`, the no-run gate for `/runs/current` | Claude Opus 5.5 | `wp/wp-46c` | merged | d70defa (7b31410, 460995f, fe51da3) | `make web-check`: Vitest 290; `make e2e`: 159 passed (130 fixtures + 29 real); `make contracts`, `make docs-site` (0 broken links) pass | initial load 139.48 kB gzip (budget 350 kB); Lab chunk 24.95 kB gzip | [wp-46c](reports/wp-46c.md) |
| WP-45 | Closing pass: merges of WP-46b and WP-46c, the documentation pass over records, board, findings, specification 01–14, READMEs, guides, index and site; three small defects fixed; owner walkthrough; final gate from a clean clone | Claude Opus 5.5 | `phase-1` | merged (committed on `phase-1` directly) | fdc5933, d70defa, b859fe7 + docs | clean-clone `make gate` exit 0 in 1,493 s: check 548 passed / 8 ignored, cases 160/160, Vitest 290, contracts, determinism 6 + 2, e2e 159, docs-site 96 pages 0 broken | `make null-market` check 1 C2 still fails (+0.214 R after costs on 33 trades), checks C1, C3 and 2 pass; `/config/keys` `meta.total` and the `--dump` broken pipe fixed | [wp-45](reports/wp-45.md) |
| WP-44 amendment | Null-market check 1 sized as the architect's amendment states: seeds 1–80, power floor (300 trades, 1,000 entered cases), C1–C3 within 3 seed-clustered SE, seeds on a thread pool; documentation | Claude Opus 5.5 | `phase-1` | committed on `phase-1` directly (local) | — | `make check` 548 passed / 8 ignored; `make docs-site` 96 pages, 0 broken links; `make null-market` pass (157 s) | A13 passes: 383 trades, C1 z +0.34, C2 z +0.38, C3 z +0.71; no defect found or needed; finding 190 | [amendment](wp-44-45-after-acceptance.md#amendment-to-part-1-of-wp-44--the-size-of-the-null-market-check-architect-2026-12-20), notes in [wp-44](reports/wp-44.md), [wp-47](reports/wp-47.md), [wp-45](reports/wp-45.md) |
| WP-48 | Documentation site motion, diagrams and styling: new theme and fonts, sigils, hero probability-cone canvas, landing pipeline flow, five generated architecture flows and five real-output terminal walkthroughs (`tools/flows/`, `make flows`, `make flows-check`), Walkthroughs guide, Mermaid legibility, page polish | Claude Opus 5.5 | `phase-1` | committed on `phase-1` directly (local) | see `git log 4f5796d..` | `make docs-site` 98 pages, 0 broken links, 0 missing anchors; `make flows-check` 20 SVGs match; `make check` green | landing first load 318 KB uncompressed (about 215 KB gzip), 14 requests; findings 191–199 | [wp-48](reports/wp-48.md) |
| WP-49 | Console screenshots in both themes: all 13 screens recaptured dark and light from one set of real-server states (`harness/wp-49/shoot.mjs` in the workbench); the landing page shows the twin that matches the site theme; the console tour note updated | Claude Opus 5.5 | `phase-1` | committed on `phase-1` directly (local) | see `git log` after 1a548a1 | `make docs-site` 99 pages, 0 broken links, 0 missing anchors; `make flows-check` 20 SVGs match; built-site theme check 26 of 26 | 13 light PNGs 2.5 MB (112–385 KB each), dark the same; finding 196 resolved; findings 200–203 | [wp-49](reports/wp-49.md) |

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
| 12-20 | WP-46b and WP-46c built on their branches in parallel |
| 12-20 13:00 | WP-45: WP-46b merged (fdc5933), WP-46c merged (d70defa, findings renumbered); integration `make gate` and `make null-market`; three defects fixed (b859fe7); documentation pass; owner walkthrough; clean-clone gate |
| 12-20 | Architect's amendment to WP-44 Part 1 (c5c46cb); null-market check 1 re-sized on `phase-1` (80 seeds, power floor, 3-SE conditions): passes, A13 passes |
| 12-21 | WP-48 documentation site pass (motion, flows, walkthroughs) on `phase-1` |
| 12-21 | WP-49 console screenshots in both themes and the theme-matched landing screenshots on `phase-1` |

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

## True totals at the final tree (WP-45)

Counted on `phase-1` at b781c96 from the clean-clone `make gate` logs (workbench `logs/wp-45/clean-gate/`, exit 0 in 1,493 s) and the tree.

| Measure | Value |
|---|---|
| Rust crates | 14 under `crates/`, plus the binary `bins/artha` |
| Rust tests, `make check` | **548 passed, 0 failed, 8 ignored** in 75 suites (clean-clone gate at b781c96) |
| by crate | api 60, core 59 (+1 ignored), models 74, eval 50, market 50 (+3 ignored), exec 41, portfolio 35, patterns 32, strategy 29, engine 29 (+4 ignored), features 28, store 22 + 1 doctest, risk 17, screener 12, binary 9 |
| `make cases` | 160 of 160 cases pass with their stored hashes, 2.8 s wall on 31 workers; catalogue 211 of 226 members covered, 15 excused with a reason; `case doc --check` 0 stale of 93 files |
| `make determinism` | engine 6, api 2 (69 s with the build) |
| Console | Vitest 290 in 24 files; Playwright 159 under `make e2e` (130 fixtures, 29 against the real binary) |
| Console bundle | initial load 130.93 kB script + 7.93 kB CSS + 0.62 kB HTML gzip = 139.48 kB (budget 350 kB); Lab chunk 24.95 kB, chart chunk 60.15 kB, both lazy |
| OpenAPI | 52 paths, 58 operations, 240 schemas (`web/openapi.json`) |
| Benchmarks | 5 criterion benches (`kernel`, `session`, `write_batch`, `minute_close`, `outcome`); last measured values in [wp-47](reports/wp-47.md) and [wp-44](reports/wp-44.md) |
| Markdown pages under `docs/` | 94 (17 example pages: README, catalogue and 15 groups; 31 package records and their index, 7 guides, 14 specification pages) |
| Documentation site | 96 pages built, 0 broken links, 0 missing anchors (`make docs-site`) |
| Decision records | 18 (ADR 001–018) |
| Findings | 190 (190 added by the null-market amendment, 2026-12-20) |
| `make null-market` | at b781c96 (old 10-seed check 1): C1 pass, **C2 fail** (+0.214 R after costs, 33 trades), C3 pass. Since the 2026-12-20 amendment (seeds 1–80, SE clustered by seed): power floor met (383 trades, 1,546 entered cases); C1 +0.0218 (SE 0.0650, z +0.34), C2 −0.0705 against −0.0923 (SE 0.0572, z +0.38), C3 +0.0269 (SE 0.0382, z +0.71): **pass**; check 2 pass (2 trades in 600 seed-sessions, 0.003 per session); 157 s for the three tests |

## True totals at c98a518 (history)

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

7. **Architect decisions not yet confirmed by the owner**: ADR 015 (calibration from every well-formed setup: shadow plans and burn-in), ADR 016 (Kelly sizing from the same outcome distribution as the edge rule), ADR 017 (the null market), ADR 018 (soft regime labels, the level correction, the optional entry-conditional outcome model); fills rounded adversely to the tick; empirical-Bayes playbook offsets in calibration (k = 50); 22 sessions of minute history; 20 burn-in sessions by default; the console in TypeScript (React); the built-in paper broker rather than a vendor's paper account; long only, flat at the close (no overnight positions). Also from [wp-32-33-follow-ups.md](wp-32-33-follow-ups.md): the exercise preset, the Bull fix, accepting 7.94 ms for the full-session outcome, the 15 API items.
9. ~~**Null-market C2** (A13): accept check 1 as measured on 33 trades, run more seeds, or change the test?~~ Answered by the architect on 2026-12-20: the check was sized (80 seeds, power floor, three-standard-error conditions), and it passes.
8. Answered by WP-32 and WP-47: with burn-in the default configuration trades without help (WP-32: 0.23 trades per reported session; WP-45: seed 2, 5 sessions, 5 trades). Short runs of some seeds still make no plan at all (seed 7's first five sessions have no setup); thresholds were not tuned to force trades.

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
| Console lists stop at the 500-row page (abstentions of multi-session runs); the console says so but cannot page | [WP-40](reports/wp-40.md) | fixed: the API pages since WP-46a (`offset`, `meta.total`), the console since WP-46c (Load more, footers count against the total), merged in d70defa |
| Desk inspector cuts "calibrated n=…" of pattern probabilities at 1440 px | [WP-40](reports/wp-40.md) | WP-42: fixed |
| Across-seed expectancy and Sharpe are 0 instead of null when every seed is below the gate | [WP-40](reports/wp-40.md) | WP-42: fixed (`null`) |
| `truth_revealed` lost on restart | I-2 reading, [WP-42](reports/wp-42.md) | WP-42: fixed (stored) |
| Debug fill check stopped a legitimate gap fill of a triggered stop | WP-42 (A6) | WP-42: fixed |
| Stated `P(target)` worse than the base rate on held-out seeds (A9) | WP-42 | fixed by WP-47: held-out Brier 0.2463 against 0.2497 (skill +0.014), merged in df163bf |
| Peak memory over the 400 MB budget on a 200-symbol run | WP-42 | fixed by WP-44 (streamed warm-up; 195 MB per worker), merged in df163bf |
| Shadow timeout exited at the close, not the bid | WP-44 (null market) | fixed by WP-44, merged in df163bf |
| Null-market check 1, C2: exercise-preset mean R after costs +0.18 on 23 trades (seeds 1–10) | [WP-44](reports/wp-44.md) | closed 2026-12-20: not a defect. The condition failed by chance on too few trades; the sized check (seeds 1–80, 383 trades) passes, C2 z +0.38 ([amendment](wp-44-45-after-acceptance.md#amendment-to-part-1-of-wp-44--the-size-of-the-null-market-check-architect-2026-12-20), [findings](findings.md) 190). Earlier: WP-47 +0.214 on 33 trades (90 % interval −0.149 to +0.567); defect hunts found none |
| Regime filter overconfident (log loss 5.9 against 1.39 uniform) | WP-42 (A8) | WP-47: soft labels and a floor, held-out log loss 1.340 (uniform 1.386); still above climatology (1.222) and Brier above uniform (0.769 against 0.75): open |
| `artha backtest --keep-events` specified but missing | WP-42 | WP-42: fixed |
| Day-type log loss on the hard market worse than uniform (1.91–2.09 against 1.609, seeds 1–20) | [WP-47](reports/wp-47.md) | open |
| Conditional entry model's full-session outcome row at the 8 ms budget line (7.78–8.29 ms over five runs; not the default) | [WP-47](reports/wp-47.md) | open |
| Row 1 of the common rules (NotWarm, StaleData, Halted) never emitted | [WP-46a](reports/wp-46a.md) (case library) | WP-46a: fixed |
| Case matcher could not reach evidence keys containing dots; 35 expectations held vacuously | [WP-46a](reports/wp-46a.md) | WP-46a: fixed, cases regenerated |
| Fifteen catalogue members (vwap_pullback outcomes, three invalidated outcomes, range_revert time stop, seven conditions) have no case | [WP-46a](reports/wp-46a.md) | open: listed with reasons in `cases/uncovered.toml` |
| `GET /backtests/sweeps/{id}` answers 404 while running, the route description said 409 | [WP-46c](reports/wp-46c.md) | resolved by WP-45: 404 is the contract (docs/04 and the server agreed); description corrected (b859fe7); the console accepts both |
| `GET /config/keys` has `meta.total` null | [WP-46c](reports/wp-46c.md) | fixed by WP-45 (b859fe7) |
| Case filter applied by the rail but not by the `g` shortcuts | [WP-46c](reports/wp-46c.md) | open |
| `artha case run --dump` panics on a closed pipe | [WP-46b](reports/wp-46b.md) | fixed by WP-45 (b859fe7), with a test |
| `make gate` on a fresh clone failed in `e2e`: a release binary compiled by `make cases` before `web/dist` existed kept serving "console not built" | [WP-45](reports/wp-45.md) (clean-clone run) | fixed by WP-45 (`crates/artha-api/build.rs`) |
| The compare 422 names the CLI flag `--unpaired` also for API and console requests | [WP-46c](reports/wp-46c.md) | open (cosmetic) |
| The playbook offset in the console's plan trail is the current one, not the one in force at plan time | [WP-46c](reports/wp-46c.md) | open (plans carry no offset evidence) |
| A growing newest-first list can show one row on two pages until the next refetch | [WP-46c](reports/wp-46c.md) | open (low) |
| No console form for `enable_only`, `reproduce` or keep-events | [WP-46c](reports/wp-46c.md) | open (CLI and API have them) |
| No switch for playbook offsets (the on/off ablation cannot be run) | [WP-46b](reports/wp-46b.md) | open (request in contract-changes) |
| `orb_long` and `vwap_pullback_long` make no trade in natural exercise runs (dev seeds 1–20) | [WP-46b](reports/wp-46b.md) | open question for the architect |
| Level correction jumps by +0.115 at 20 cases | [WP-47](reports/wp-47.md) | open |
| Young playbooks stay at zero size under Kelly while their offset is untrusted | [WP-44](reports/wp-44.md) | open (by design of the widening; owner decision) |
| `RegenData` (API chart history) runs the whole warm-up, not the streamed one | [WP-44](reports/wp-44.md) | open (memory of the API process only) |
| CLI output hashes differ across invocations (run id from the wall clock) | [WP-44](reports/wp-44.md) | open; `artha reproduce` checks reproduction |
| Null-market check 1, C2, on the final tree: +0.214 R after costs on 33 trades (unchanged, deterministic) | [WP-45](reports/wp-45.md) | closed 2026-12-20 by the architect's amendment: the sized check passes (383 trades, C2 z +0.38) |
