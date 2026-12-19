# Work packages — Phase 1

How Phase 1 is built: frozen contracts first, then packages that each own a disjoint set of paths and are built in parallel on their own branch, then an integration pass per wave. Specification work and algorithm design are done on the most capable model; packages are built by Opus builders from this page and the pages it names.

## Builder protocol (every package)

1. **Worktree.** `git -C <repo> worktree add <workbench>/wt/<wp> -b wp/<wp> phase-1`, where `<repo>` is the repository root and `<workbench>` is `../ARTHA-SIDDHI-workbench`. Work and commit only there. Never push.
2. **Build output.** `export PATH="$HOME/.cargo/bin:$PATH"; unset CONDA_PREFIX; export CARGO_TARGET_DIR=<workbench>/cargo-target/<wp>`. Check `df -h ~` before the first full build; stop below 200 GB free.
3. **Read** `AGENTS.md`, your package section below, the documents it names, `CODEMAP.md`, and the `README.md` of any crate you call. Do not read `docs/research/` unless your section names a page.
4. **Own** only the listed paths. `artha-core`, the root `Cargo.toml`, `Cargo.lock` conflicts, `web/src/main.tsx`, `web/package.json` and `web/src/lib/types.ts` belong to the integrator: if you need a change there, make the smallest additive change you can, list it under "Shared-file changes" in your report, and expect the integrator to reconcile it. Never rename or remove a core field.
5. **Test** as your section says. `cargo fmt --all --check`, `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>` must pass (console packages: `npm run check` and the package's Playwright spec).
6. **Document.** Fill the crate's `README.md` (purpose, public surface, invariants, how to test; ≤ 60 lines). Give every public item a one-line doc comment. Correct the specification page if you had to deviate, and say so in the report.
7. **Commit** in small steps with plain-sentence messages ending in `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
8. **Report** (≤ 300 words, also saved to `<workbench>/reports/<wp>.md`): what was built; commands run with their real results; anything stubbed; shared-file changes; contract-change requests; notes for the engine and API packages (exact entry-point names).

## Waves

| Wave | Packages | Then |
|---|---|---|
| 0 | WP-00 Rust foundation · WP-01 console foundation | merge |
| 1 | WP-10 … WP-18 (all pure crates and the store) · WP-20 … WP-22 (console screens on fixtures) | integration I-1 |
| 2 | WP-30 engine → WP-31 API and binary | integration I-2 |
| 3 | WP-40 console on the real API · WP-41 documentation site · WP-42 acceptance | integration I-3, hand-over |

## Wave 1 — pure crates

### WP-10 `siddhi-features`
- **Owns** `crates/siddhi-features/**`.
- **Read** [06 §1–5](../06-features-and-screener.md); [research/02](../research/02-volatility-indicators.md) §3–6 for the range-based volatility formulas only.
- **Build** the `Indicator` trait and `batch`; every indicator of 06 §2; `Aggregator`; `SymbolState` with `warm_up`, `on_session_open`, `on_minute`, `on_session_close`, `bars`, `indicator_series`; all fields of `IntradayFeatures` and `DailyFeatures`; `DataQuality`.
- **Accept** golden values for each indicator computed independently in the test (naive reference implementations in the test module); property tests streaming = naive on random bars; edge cases (zero volume, zero range, gaps, constant price, missing minute); no feature reads a bar in progress; a `criterion` bench `minute_close_200_symbols` under 150 µs for features only.

### WP-11 `artha-market`
- **Owns** `crates/artha-market/**`.
- **Read** [05](../05-mock-market.md) in full; [03 §3, §8](../03-contracts.md).
- **Build** `SyntheticMarket` implementing `MarketProvider`: addressed random streams, universe, regime chain, factors, episodes, day types and drift profiles, volatility layers, jumps, gaps, catalysts, sub-step bars, volume, quotes, halts, warm-up data, truth, scripts, future splice, fault injection. Events come out in kernel tie order.
- **Accept** every row of 05 §11 as a test (statistical ones over seeds 1–10 may be `#[ignore]`d behind a `make` target if slow, but must be run and reported); determinism; splice leaves the prefix bit-identical; all bars valid; a bench for one session of 200 symbols ≤ 40 ms in release.

### WP-12 `siddhi-models`
- **Owns** `crates/siddhi-models/**`.
- **Read** [07 §1–3, §6–9](../07-siddhi-inference.md).
- **Build** `VolModel` (EWMA, pooled log HAR by ridge normal equations, seasonal profile, intraday pace update); `RegimeModel` (regularised Baum–Welch with scaled forward–backward, label mapping, filter, intraday nowcast, scheduled refit); `barrier_prob_analytic`; `simulate_outcome` (antithetic Student-t paths, seasonal volatility, drift path, Brownian-bridge barrier check, R outcomes and excursions, addressed random stream); calibration (`isotonic_fit`, `Calibrator` with the three statuses and Wilson intervals, temperature fit by golden section); scores (`brier`, `log_loss`, `reliability`, ECE).
- **Accept** the tests of 07 §6.3; HAR recovers known coefficients from simulated log-RV panels; the HMM recovers a simulated 3- and 4-state chain's parameters within tolerance and its filtered probabilities sum to 1 and never use future data (prefix test); isotonic output is monotone and matches a hand example; Wilson against known values; the properties 12–14 of [13 §2](../13-testing-and-gates.md); a bench: one outcome estimate ≤ 4 ms.

### WP-13 `artha-portfolio` and `artha-risk`
- **Owns** `crates/artha-portfolio/**`, `crates/artha-risk/**`.
- **Read** [09](../09-portfolio-and-risk.md) in full; [03 §6–7](../03-contracts.md); [08 §2](../08-strategies-and-plans.md).
- **Build** `Ledger`, `Positions` (emitting `Trade` on close, tracking excursions), `Buckets`, `PortfolioView` and snapshot, `size_plan`, `allocate`; the gate `evaluate` with every `RiskCode`, `GateState` (order-rate window, seen keys), kill-switch and loss-limit logic.
- **Accept** the tests of 09 §7, including property tests of invariants 1–8 over random operation sequences (at least 10,000 cases in CI configuration), and the one-case-per-code gate table.

### WP-14 `artha-exec`
- **Owns** `crates/artha-exec/**`.
- **Read** [10](../10-paper-execution.md) in full; [03 §7](../03-contracts.md).
- **Build** the `Broker` trait, `PaperBroker` (state machine, brackets, OCO, expiry, the fill rules of §3, participation cap, halts, fees), the shadow tracker. `ExecConfig` and the cost functions are in core already; use them.
- **Accept** the tests of 10 §8.

### WP-15 `artha-eval`
- **Owns** `crates/artha-eval/**`.
- **Read** [11](../11-evaluation-and-backtest.md) in full; [07 §7.3](../07-siddhi-inference.md).
- **Build** `summarize`, `groups`, `calibration`, `truth_report`, `stationary_bootstrap_ci`, `psr`, `deflated_sharpe`, `aggregate`, and the `InferenceRecord` input type it needs (a plain collection of the regime, day-type posterior snapshots at the four clock times, episode hypotheses, volatility forecasts and end-of-day labels per session — define it here and document it for the engine).
- **Accept** the tests of 11 §9.

### WP-16 `artha-store`
- **Owns** `crates/artha-store/**`.
- **Read** [03 §10](../03-contracts.md); [02 §6, §8](../02-architecture.md); [04](../04-api.md) for the queries the API will need.
- **Build** on `rusqlite` (bundled): open with WAL and migrations from embedded SQL; a `Writer` that applies a batch of `OutputEvent`s for a run in one transaction (routing each body to its table, updating `runs.last_seq` and `clock_ms`, thinning `portfolio` to 5-minute rows); a `Reader` with typed, paginated queries for every list and detail endpoint of 04 (by status, strategy, bucket, symbol, cursor); run CRUD; truth, resolutions and report storage; `delete_run`.
- **Accept** round-trip tests for every stored type on a temporary database; pagination and filters; a write batch of 5,000 events under 100 ms; reopening an existing database; concurrent reader during writes.

### WP-17 `siddhi-patterns`
- **Owns** `crates/siddhi-patterns/**`.
- **Read** [07 §4–5](../07-siddhi-inference.md); [06 §6.4](../06-features-and-screener.md).
- **Build** the template bank and `DayTypeFilter` (running Girsanov log likelihood ratios on 5-minute increments, tempered posterior with log-sum-exp, best template per class, posterior-mean drift path, intervals); `label_day`; `episode_scores`; `pump_risk`.
- **Accept** on paths simulated in the test from each template plus Brownian noise the posterior of the true class exceeds the others' on average by mid-session and its mean log loss beats uniform; a zero-drift path favours Range; probabilities valid at every step; the filter gives the same result fed bar by bar or replayed; the labeller's rules each have a constructed case; `pump_risk` on a constructed pump-like feature set scores ≥ 60 and on a large-cap ≤ 10.

### WP-18 `artha-screener` and `artha-strategy`
- **Owns** `crates/artha-screener/**`, `crates/artha-strategy/**`.
- **Read** [06 §6](../06-features-and-screener.md); [08](../08-strategies-and-plans.md) in full; [03 §5–6](../03-contracts.md).
- **Build** `scan` with eligibility, score, tags, ranking and the early-session rule; the `Strategy` trait, `Registry`, the six playbooks with named parameters from `StrategiesConfig`, `invalidated` for each, and a `common_rules` function implementing 08 §3 that the engine will call after it has the outcome estimate.
- **Accept** the tests of 08 §7 that do not need the engine (construct feature sets and posteriors directly); ranking is stable and independent of input order; every rejection code reachable; every playbook has a proposing case, a forming-but-abstaining case and a skip case.

## Wave 1 — console screens (on the fixture server)

Each screen package owns its `web/src/pages/<name>/` folders, the matching `web/e2e/<name>.spec.ts` and `web/test/<name>-*.test.ts`, and may add fixture builders under `web/fixtures/` in new files. Read [12](../12-frontend.md) (all), `web/README.md`, [04](../04-api.md), and the §-references below. Acceptance for each: `npm run check` passes; a Playwright spec per screen covering typical, empty and error fixtures, keyboard operation and axe (no serious or critical violations) in both themes; screenshots saved to `<workbench>/reports/<wp>/`.

| Package | Screens | Spec |
|---|---|---|
| WP-20 | Desk (`pages/desk`), Symbol (`pages/symbol`) | 12 §6.1–6.2 |
| WP-21 | Plans (`pages/plans`), Portfolio (`pages/portfolio`), Orders (`pages/orders`) | 12 §6.3–6.5 |
| WP-22 | Evaluation (`pages/evaluation`), Lab (`pages/lab`), Settings (`pages/settings`) | 12 §6.6–6.8; [11 §6](../11-evaluation-and-backtest.md) for the report shapes |

## Wave 2

### WP-30 `artha-engine`
- **Owns** `crates/artha-engine/**`.
- **Read** [02](../02-architecture.md) in full; [03 §8–9](../03-contracts.md); [13 §2–3](../13-testing-and-gates.md); the README of every crate; the sections of 07, 08, 09, 10 that describe what the kernel does (07 §1, §7.1; 08 §1, §3, §5; 09 §4–5; 10 §2, §6).
- **Build** `Kernel` (`new`, `step`, `view`) wiring the eleven stages of 02 §4 in order; scheduling by virtual time (scans, bucket changes, flat-by, refits at session open, settlement); plan life cycle and status events; bracket intents; position management exits; shadow resolution feeding the calibrator; the inference record for evaluation; `KernelView` (features, bars, indicator series, latest inference, portfolio, working orders); the two drivers — `run_backtest(cfg) -> RunOutcome` (blocking) and a steppable `PaperSession` (advance by minute, scan, bucket or session; apply commands at step boundaries) with no async in the crate; an output-stream hasher.
- **Accept** the determinism, speed-independence and shifted-future tests of 13 §3; truth isolation; invariants 1–11 checked after every step in debug builds; an end-to-end test: seed 7, 50 symbols, 3 sessions → non-empty candidates, plans, decisions, orders, fills, trades, and every funded plan has allocation and an approved decision; kill-switch and daily-loss scenarios with the `stress_gap` script; benches for the budgets of 02 §10 (report actual numbers; flag any miss).

### WP-31 `artha-api` and `bins/artha`
- **Owns** `crates/artha-api/**`, `bins/artha/**`, `web/openapi.json` (generated), the `contracts`, `run`, `determinism`, `bench`, `e2e` targets of the `Makefile`.
- **Read** [04](../04-api.md) in full; [02 §5–6, §9, §12–13](../02-architecture.md); the READMEs of `artha-engine` and `artha-store`.
- **Build** the axum application: every endpoint of 04 with the envelope and error mapping; the run driver task with virtual-clock pacing (pause, step, speeds, unpaced), command queue, published snapshots (`ArcSwap`), store writer task, broadcast hub with per-channel sequence numbers, throttles and snapshot-on-subscribe; WebSocket handler; backtest worker pool with progress; regeneration of bars for stored runs; OpenAPI via `utoipa` with `artha openapi [--check]`; embedded console (`rust-embed` of `web/dist`, SPA fallback, cache headers) behind a feature so the server also runs without a built console; `artha serve|backtest|gen|report|openapi`; configuration loading with `figment`; structured logging.
- **Accept** integration tests against an in-process server: every endpoint returns a body that validates against the generated schema; clock control; a WebSocket client receives ordered frames, survives a forced gap by resubscribing, and a slow client is dropped; `artha backtest --seeds 1..3 --sessions 3 --universe 50` writes a report; start-up under 3 s; refuses to bind to a non-loopback address without the explicit setting.

## Wave 3

### WP-40 console on the real API
- **Owns** `web/**`.
- **Build** replace the provisional types with the generated schema (`npm run contracts`), fix every resulting type error, run the console against the binary, repair mismatches between screens and real payloads, and write the end-to-end suite of [13 §6](../13-testing-and-gates.md) A3, A4 (through the UI), A10 against the binary at seed 7.
- **Accept** `npm run check`, `make e2e`, bundle budget; no fixture-only code paths left in screens (fixtures remain for `dev:fixtures` and unit tests).

### WP-41 documentation site
- **Owns** `website/**`, `.github/workflows/docs-site.yml`, `docs/README.md` navigation, `docs/guides/**` (new: getting started, a tour of the console, running a backtest, reading a report, debugging guide).
- **Build** with the `astro-docs-site` skill in `~/Documents/Repositories/Skills/astro-docs-site`, reading `docs/` directly; project theme; true statistics counted from the repository; Mermaid enabled; link checker at zero.
- **Accept** `make docs-site` passes; screenshots of the landing page and one docs page in `<workbench>/reports/wp-41/`.

### WP-42 acceptance
- **Owns** nothing by default; fixes defects wherever they are, in small commits, and records each.
- **Build** run every row of [13 §6](../13-testing-and-gates.md); fix what fails; write `<workbench>/HANDOFF.md` (state, how to run, how to resume) and `docs/guides/debugging.md` (where each kind of fault shows up, how to reproduce a run from its seed, log locations, known limits).
- **Accept** a table A1–A12 with evidence for each row, honest about any that do not pass.

## Integration passes

The integrator merges the wave's branches into `phase-1` (no fast-forward, one merge per package), reconciles shared-file changes and contract-change requests (recording them in [contract-changes.md](contract-changes.md)), runs `make check` and `make web-check`, fixes cross-package breaks, regenerates `CODEMAP.md`, removes merged worktrees and their build output, and updates `<workbench>/HANDOFF.md`.
