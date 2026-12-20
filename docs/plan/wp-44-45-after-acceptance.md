# WP-44 and WP-45 — after the acceptance run

Written 2026-12-19 from the measurements of WP-32 ([reports/wp-32.md](reports/wp-32.md) once its record is in the repository). WP-44 changes Rust; WP-45 is the closing documentation pass. Both start after WP-42.

---

## What the WP-32 measurement showed

Default configuration, 5 seeds × 60 sessions × 200 symbols, synthetic market model 2:

- The platform now trades without help: 68 trades in 300 seed-sessions, at least one trade in 15 % of sessions.
- `p_raw` is ordered correctly but far too low: mean 0.28 against an observed target rate of 0.51 over 323 entered cases. Calibration corrects the level, and after it the skill is close to zero (Brier skill +0.015 on reported sessions): the stated probabilities carry the base rate and little more.
- For `range_break_long` the pooled map is worse than the base rate (skill −0.105), because that playbook's target rate (0.58) differs from the pooled one and it has fewer than `n_cal` cases of its own.
- **Unselected** well-formed setups average +0.77 R once entered. No real market pays that to a breakout rule. The synthetic market rewards momentum strongly, by construction of its day types.
- With 22 sessions of minute history, peak memory is 435–736 MB against a budget of 400 MB.

None of these is a fault in the code that was built. They are three things the design did not yet have: a market on which nothing should work, a calibration that respects differences between playbooks before each has 100 cases, and a warm-up that does not hold what it no longer needs.

---

## WP-44 — Null market, playbook offsets, warm-up memory

### Part 1 — The null market (ADR 017)

**A platform that finds an edge must be shown a market that has none.** If the platform reports a significant edge there, the cause is look-ahead, optimistic fills or a counting error, and nothing else can find those as directly.

- `MarketConfig` gains `drift_scale: f64` (default 1.0, range 0–2, part of the config hash). It multiplies every *directional* term of the generator of [05](../05-mock-market.md): day-type drift profiles, multi-day episode drift, the drift part of catalysts and the directional part of gaps. It does not touch volatility, regime switching, the volume profile, jumps (which stay symmetric), halts, spreads or correlation. With `drift_scale = 0` every log-price is a martingale apart from the variance correction, whatever the day type says; truth labels are still written (they then describe volatility shape only).
- Named market presets, usable wherever the `exercise` preset is (`--market-preset`, `"market_preset"` in `POST /runs` and backtests): `standard` (the defaults), `null` (`drift_scale = 0`), `hard` (`drift_scale = 0.35`). A run on the null market is labelled `null market: ` and reports carry a `NULL_MARKET_NOTICE` beside the synthetic notice. The console shows a NULL mark from `config.market.drift_scale == 0`.
- Generator test: on the null market, for each day type, the mean open-to-close return over 2,000 symbol-sessions is within 3 standard errors of zero, and the mean return in the 30 minutes after a new 30-minute high is within 3 standard errors of zero (no momentum left).

**The check** (`make null-market`, slow, run in acceptance but not in `make check`): 10 seeds × 60 sessions × 200 symbols on the null market, twice.

1. With the `exercise` preset (edge rule off, fixed sizing): this measures the machinery. Expectancy in R **before costs** must have a 90 % stationary-bootstrap interval that contains zero; **after costs** its mean must be below zero. The mean R of all entered shadow and real cases must be within 3 standard errors of minus the mean cost in R.
2. With the default configuration: report how many trades occur and their expectancy. Calibrated probabilities should sit at the driftless level and the edge rule should refuse nearly everything. More than 0.05 trades per session, or an expectancy interval wholly above zero, is a failure to investigate.

If check 1 fails, there is a real defect: find it. The usual suspects, in order: a fill at a price the bar did not offer after the order existed; a stop-entry filled on the bar that created it; an outcome marked at a bar's high or low instead of its close; a feature using the bar still forming; the shadow tracker entering at the trigger without the spread; survivorship in which cases are counted. Fix the defect, add a test that fails without the fix, and record it in [findings.md](findings.md). Do not adjust the bounds of the check.

Also run check 1's measurement on the `standard` and `hard` markets and put the three side by side in the report, so the owner can see how much of the standard market's result is the generator's momentum.

### Part 2 — Playbook offsets in calibration

[07 §7.2](../07-siddhi-inference.md) uses the pooled map for a playbook with fewer than `n_cal` cases. That ignores what is already known about the playbook. Replace it with an empirical-Bayes offset:

```
δ_s = ȳ_s − mean over the playbook's cases of iso_pool(p_raw_i)      (ȳ_s: the playbook's observed target rate)
w_s = n_s / (n_s + k_s)                                              k_s = 50
p   = clip( iso_pool(p_raw) + w_s·δ_s , 0.01, 0.99 )                 for 0 < n_s < n_cal
```

- At `n_s ≥ n_cal` the playbook's own map is used, as now. At `n_s = 0` the pooled map is used unchanged.
- The interval keeps the half-width the pooled map gives (Wilson, with the `Shrunk` widening where it applies), recentred on `p`, and is widened by `(1 − w_s)·|δ_s|` on each side: an offset that is not yet trusted is uncertainty.
- The status is the pooled map's status. `Prob.n` stays the pooled count; the calibration report shows `n_s`, `δ_s` and `w_s` per playbook.
- The offset is fitted at session open with the maps and frozen for the session.
- Tests: two simulated playbooks sharing `p_raw` but with target rates 0.35 and 0.60, 60 cases each: the Brier score with offsets is lower than with the pooled map alone for both; with identical playbooks `|δ_s|` stays within sampling error and the scores agree; `w_s → 1` as `n_s` grows.
- Measurement: repeat the default 5 × 60 × 200 backtest on the standard market and report Brier skill per playbook before and after (the WP-32 table is the "before").

### Part 3 — Warm-up memory

The volatility forecast needs 22 sessions of **daily** realised variance and the seasonal profile, not 22 sessions of minute bars.

- The warm-up streams sessions one at a time. For a session older than the features' retention (10 sessions) it keeps only the daily summaries the models need (realised variance, the seasonal accumulators, the daily bar) and drops the minute bars before generating the next.
- The 400 MB budget of [02 §10](../02-architecture.md) then holds with the default of 22 days; state the measured peak (three runs). A backtest worker's peak is reported separately, and `artha backtest` prints the expected memory for the chosen number of workers.
- The output hash must not change (the same numbers reach the models).

### Record

`docs/plan/reports/wp-44.md` with the headings of AGENTS.md, including the three-market table of Part 1, the null-market check results, the per-playbook skill table of Part 2 and the memory figures of Part 3. Update docs 02, 04, 05, 07, 11 and 13 (the null market becomes acceptance item A13 and a rule in §5), the ADR index (017), `contract-changes.md`, the status board and the findings log.

---

## WP-45 — Closing documentation pass

After WP-44 is merged. The rule is the section "Documentation is part of the work" of AGENTS.md; this package brings the whole repository up to it.

1. **Records** for every package that does not have one in `docs/plan/reports/` (WP-32, WP-33, WP-40 both passes, WP-42, WP-43, and any integration pass), from the builders' reports, the journals and the git history, in the same depth as the existing ones. Correct existing records where a later package changed what they describe.
2. **Status board** complete and true for every wave; totals re-counted from the final tree (tests by suite, benchmarks, bundle sizes, pages).
3. **Findings log** extended with everything waves 2b and 3 met.
4. **Specification against the code**, page by page (01–14): every formula, default, unit, sign, rounding rule and edge case stated matches the code and `config/*.toml`; every public type in 03 and every endpoint, field and channel in 04 matches `artha-core` and `web/openapi.json`; no sentence still describes as planned something that is built, or as built something that is not. List every mismatch found and what was corrected.
5. **Crate and folder READMEs** current: module layout, public surface, invariants, how to run that part's tests and benchmarks.
6. **Guides**: every command run as written; the console tour matches the screens; the debugging guide covers the null market and the two presets.
7. **Index and site**: `docs/README.md` and the site navigation link the plan pages, the records, the status board and the findings; landing-page figures re-counted; `make docs-site` green with 0 broken links.

---

## Amendment to Part 1 of WP-44 — the size of the null-market check (architect, 2026-12-20)

**What happened.** Check 1 as written above failed on its second condition in WP-44, WP-47 and the closing pass: mean R after costs of +0.181 and then +0.214, on 23 and then 33 trades, with 90 % intervals of [−0.217, 0.599] and [−0.149, 0.567]. Three audits found no fill outside its bar, no entry at or before the bar of its plan, and trade R equal to shadow R. On development seeds 11–90 the same measurement gave −0.052 (standard error 0.058, 401 trades) and −0.116 (439 trades).

**The fault is in the check, and it is mine.** "The mean after costs must be below zero" is a condition on a point estimate. With about 30 trades the standard error of the mean is about 0.22 R, so if the true mean is minus the cost (about −0.08 R) the estimate still comes out above zero roughly one time in three. A check that fails a correct platform one time in three teaches nothing, and the instruction "do not move the bounds" was right to hold the builders to it and wrong to leave it unsized. The first condition had the same weakness in a milder form: a 90 % interval excludes a true zero one time in ten.

**The check, sized.** It replaces the three conditions of check 1; check 2 is unchanged.

- Seeds **1–80** × 60 sessions × 200 symbols, null market, `exercise` preset, burn-in 5 (as now, so the exercise run has trades).
- **Power floor.** At least 300 trades and 1,000 entered cases, otherwise the check fails as *underpowered*. At 300 trades the standard error is about 0.07 R, so a leak worth +0.2 R a trade stands three standard errors clear.
- Standard errors are clustered by seed, as the test already does for cases.
- **C1.** Mean R before costs (at quote mids) within 3 standard errors of 0.
- **C2.** Mean R after costs within 3 standard errors of minus the mean cost in R of those trades. In words: after costs the platform loses the costs, no more and no less.
- **C3.** Mean R of entered shadow and real cases at mids within 3 standard errors of 0, as now; at least 90 % priced at mids, as now.
- The test prints, besides the three verdicts: trades, cases, each mean with its standard error and z, and the smallest edge it could have detected (3 standard errors).
- The three-market table keeps seeds 1–10 so it stays comparable with the WP-44 record; the null row of that table is no longer a verdict.

A failure is still a defect to find, and these bounds do not move. The earlier results stay in the records as they were measured; acceptance item A13 is re-run against this check and reported as it comes out.
