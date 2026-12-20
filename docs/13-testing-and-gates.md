# 13 — Testing and gates

## 1. Layers

| Layer | What is tested | How |
|---|---|---|
| Indicators | Numerical correctness; streaming equals batch; edge cases | Golden values (relative tolerance 1e-9); property tests; cross-check against an independent crate |
| Models | Each estimator recovers known parameters on simulated data; probabilities are valid; analytic and simulated answers agree | Property tests; closed-form oracles ([07](07-siddhi-inference.md)) |
| Synthetic market | Determinism; bar invariants; statistical targets of each regime, episode and day type; truth labels consistent with the path | Fixed seeds; distribution tests with tolerances ([05 §10](05-mock-market.md)) |
| Screener, strategies | Eligibility and ranking; each playbook proposes on its scripted day type and abstains on the others; every plan is well-formed | Scenario fixtures; snapshot tests |
| Portfolio and risk | Ledger invariants; sizing bounds; every risk code reachable and correct | Property tests over random event sequences; table-driven cases |
| Execution | Order state machine; fill rules; conservatism (no fill better than the rule allows); OCO and bracket behaviour | Table-driven bars; property tests |
| Kernel | Determinism; no look-ahead; recovery | Double run and hash; shifted-future test (§3) |
| Store | Round trip of every stored type; migration from empty | Temporary database |
| API | Responses match the OpenAPI document; clock control; WebSocket ordering and recovery | Integration tests against an in-process server |
| Console | Pure models; critical flows; accessibility | Vitest; Playwright with axe against the binary at a fixed seed |
| Performance | Budgets of [02 §10](02-architecture.md) | `criterion` with stored baselines |

## 2. Properties that must hold

Ledger and portfolio (checked after every kernel step in debug builds and in property tests):

1. `settled ≥ 0`, `unsettled ≥ 0`, `reserved ≥ 0`, `reserved ≤ settled`.
2. `Σ bucket.used + Σ bucket.reserved ≤ equity` and each bucket's `used + reserved ≤ envelope`.
3. `equity = settled + unsettled + Σ position market value`, exactly, in micro-dollars.
4. The ledger replays to the current cash state from the opening deposit.
5. A duplicate idempotency key never creates a second order.
6. No order exists without an approved risk decision that references it.
7. With the kill switch engaged, no entry order is created; exits still work.
8. Position quantity is never negative under the Phase 1 policy.

Execution:

9. A buy never fills below the bar's low or above its high; a limit buy never fills above its limit; a stop sell never fills above its stop in the bar that triggers it (the unfilled remainder of a triggered stop is a market sell at the following bars' prices, which may lie above the stop: [10 §3.6](10-paper-execution.md#36-quantity-and-partial-fills)).
10. An order created at step *t* does not fill at step *t*.
11. Filled quantity never exceeds order quantity or the participation cap of the bar.

Inference:

12. Every probability vector sums to 1 within 1e-9 and has no negative entry.
13. `lo ≤ p ≤ hi` for every `Prob`.
14. Calibration is monotone: a higher raw probability never maps to a lower calibrated one.

## 3. Determinism and look-ahead

- **Double run.** The same `RunConfig` run twice yields the same SHA-256 over the serialised output-event stream. Run for three seeds in CI on a 50-symbol, 5-session configuration.
- **Speed independence.** A paper run stepped manually, played at 60× and run unpaced gives the same hash.
- **Shifted future.** Take a run to time *t* and record the hash of its output prefix. Regenerate the market with everything after *t* drawn from a different seed (the generator supports a `future_seed_from` switch). The prefix hash must not change. This is the test that proves no stage reads ahead.
- **Truth isolation.** `artha-engine` has no dependency path to the truth types' constructors: a compile-time check (the kernel's inputs are `InputEvent` only) plus a test that a run's output is identical with truth generation disabled.

## 4. Commands

```bash
make check        # cargo fmt --check · cargo clippy --workspace --all-targets -- -D warnings · cargo test --workspace
make web-check    # npm run check in web/: biome · tsc --noEmit · vitest
make contracts    # regenerate web/openapi.json and web/src/lib/schema.d.ts; fails if they differ from the committed files
make determinism  # the double-run, speed and shifted-future tests
make bench        # criterion benchmarks against the stored baselines
make e2e          # build the console, start the binary at a fixed seed, run Playwright
make docs-site    # build website/ and run the link checker
make market-stats # statistical targets of 05 §11 and the null market's generator test (slow, release)
make null-market  # the null-market checks of §5 rule 9 (slow, release; not part of make check or make gate)
make cases        # the case library (11 §10): every case passes its expectations and stored hash, the catalogue is complete, the example pages are current (make case-docs-check)
make case-docs    # regenerate the example pages (docs/examples, docs/assets/cases) from real case runs
make gate         # check, cases, web-check, contracts, determinism, e2e, docs-site, in that order (not bench, market-stats, null-market or case-docs); prints one line per target with its time; GATE_LOG_DIR=<dir> keeps each target's output
```

`make gate` runs every target even after one fails and exits 1 if any failed. CI (GitHub Actions, `.github/workflows/`) runs less than the gate: `ci.yml` has a `rust` job (fmt, clippy, tests, code map current) and a `web` job (`npm run check`, `npm run build`); `docs-site.yml` builds the site, checks links and anchors and deploys to Pages on `main`. Contracts, determinism, the case library and the Playwright suites run only through `make gate` locally; Phase 1 has no CI job for them.

## 5. Rules that prevent self-deception

1. Point in time only: a feature may use only data whose release time precedes the decision.
2. Baselines exclude the bar being scored.
3. Calibration maps are fitted on cases resolved **before** the session they are applied to (walk-forward), never on the cases they score.
4. Tuning and measurement use different seeds. The seeds 1–100 are for development; 1001–1100 are held out and are run only for a report, never while changing parameters.
5. Every reported ratio carries its sample size and an interval. Below 30 trades a ratio is not reported.
6. The number of configurations tried is recorded and used in the deflated Sharpe ([11 §4](11-evaluation-and-backtest.md)).
7. Same-bar ambiguity is resolved against the strategy.
8. A result on the synthetic market is a statement about the code and the generator, not about any real market. Reports print this line.
9. **Nothing may find an edge on the null market** (WP-44, [ADR 017](adr/README.md); sized by the architect's amendment of 2026-12-20, [wp-44-45-after-acceptance](plan/wp-44-45-after-acceptance.md#amendment-to-part-1-of-wp-44--the-size-of-the-null-market-check-architect-2026-12-20)). With `market.drift_scale = 0` ([05 §4.1](05-mock-market.md)) every directional term of the generator is off, so an edge reported there comes from look-ahead, optimistic fills or a counting error. `make null-market` (slow, not part of `make check` or `make gate`; `crates/artha-engine/tests/null_market.rs`, 60 sessions × 200 symbols per seed, the default 5 burn-in sessions) runs two checks and one measurement:
   - **Check 1, the exercise preset on the null market, seeds 1–80.** R before costs is each trade valued at the quote mids of its entry and exit minutes, in units of its plan's risk per share; R after costs is the trade's own `r`; a trade's cost in R is `R_mid − R`. Every standard error is clustered by seed (`√(G/(G−1)·Σ_g e_g²)/n`, `e_g` the sum of a seed's deviations from the mean, G = 80).
     - **Power floor.** At least 300 trades and 1,000 entered cases, otherwise the check fails as *underpowered*. At 300 trades the standard error of a mean R is about 0.07 R, so a leak of +0.2 R a trade stands three standard errors clear.
     - (C1) The mean R before costs is within 3 standard errors of 0.
     - (C2) The mean R after costs (all trades) is within 3 standard errors of minus the mean cost in R of the trades priced at mids. In words: after costs the platform loses its costs, no more and no less.
     - (C3) The mean R of entered shadow and real cases (one share, valued at the mids of their entry and resolution minutes) is within 3 standard errors of 0; at least 90 % of trades must be priced at mids.
     - The test prints the power floor, then one line per condition: n, mean, target, standard error, z = (mean − target)/SE, the smallest edge it could have detected (3 SE) and PASS or FAIL; then the wall time.
   - **Check 2, the default configuration on the null market, seeds 1–10.** More than 0.05 trades per session, or a 90 % stationary-bootstrap expectancy interval wholly above 0, fails.
   - **The three-market table** (exercise preset on `standard`, `hard` and `null`, seeds 1–10) is a measurement kept comparable with the WP-44 record, not a verdict: its null row is no longer a condition.
   Why the sizes: the first form of check 1 (10 seeds; "mean after costs below 0" and "90 % interval before costs contains 0") rested on 23–33 trades, where the standard error of the mean is about 0.22 R; with a true mean of minus the cost (about −0.08 R) the point estimate comes out above 0 roughly one time in three, so the check failed a correct platform by chance (finding in [findings.md](plan/findings.md)). Seeds run in parallel on a pool of `available_parallelism` threads and are merged in seed order, so the result does not depend on scheduling; on a 32-core machine the target takes about 160 s after the build.
   A failure of either check is a defect to find and fix with a test that fails without the fix; the bounds are not moved.

## 6. Phase 1 acceptance

| # | Check | Evidence |
|---|---|---|
| A1 | `make gate` passes on a clean checkout | Command output |
| A2 | `artha serve` starts in under 3 s and serves the console | Start log |
| A3 | A paper run of 3 sessions on seed 7 at 600× completes; candidates, plans, decisions, orders, fills, trades and evaluation are non-empty and consistent with each other | End-to-end test |
| A4 | Pause, step by minute, scan and bucket, and speed changes work and do not change the run hash | Determinism test |
| A5 | Every plan in A3 has a trail: allocation, decision with all checks, and either orders or a rejection reason | API test |
| A6 | Ledger properties 1–8 hold over 20 seeds × 20 sessions | Property/backtest test |
| A7 | A 20-seed × 20-session backtest on 200 symbols finishes within the budget and stores a report | Benchmark and report |
| A8 | The truth report shows regime accuracy and day-type log loss better than the uniform baseline on held-out seeds | Report |
| A9 | Stated P(target) is no worse than the base-rate baseline in Brier score on held-out seeds once calibrated | Report |
| A10 | Each of the eight console screens renders with typical, empty and error data, passes axe, and works by keyboard | Playwright |
| A11 | The documentation site builds with zero broken links | Link checker |
| A12 | No outbound network call occurs during any test | Test run with the network denied where the platform allows; code search for clients |
| A13 | On the null market nothing finds an edge: `make null-market` passes both checks of §5 rule 9 as sized by the 2026-12-20 amendment (check 1: seeds 1–80, power floor, C1–C3 within 3 seed-clustered standard errors; check 2: seeds 1–10) (WP-44) | `make null-market` output |
| A14 | The case library passes: every case meets its expectations and stored output hash, every catalogue member has a case (or, for a non-enum member, a recorded reason in `cases/uncovered.toml`), and the example pages are current ([11 §10](11-evaluation-and-backtest.md), WP-46) | `make cases` output |

A8 and A9 are statements about the pipeline on synthetic data. They show that inference carries information and that calibration works; they are not evidence of an edge.
