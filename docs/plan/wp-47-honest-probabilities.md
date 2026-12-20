# WP-47 — Probabilities that hold on held-out seeds

Written 2026-12-20 from the acceptance run ([reports/wp-42.md](reports/wp-42.md)). It changes Rust only and runs after WP-44, before the case library (WP-46), so the cases pin the final numbers.

---

## What acceptance showed

Held-out seeds 1001–1020, 60 sessions, 200 symbols, default configuration:

| Item | Measured | Reading |
|---|---|---|
| A9 `P(target)` | Brier 0.2586 against a base rate of 0.2495; stated about 0.26, observed 0.44–0.49; 4 of 911 cases at `Calibrated` | **fails**. Most cases are served at `Uncalibrated`, where the stated probability is the raw one |
| A8 regime | accuracy 0.40 (uniform 0.25, persistence 0.396); log loss 5.95 against 1.386 for uniform | passes on accuracy only. A log loss of 5.95 means the true regime often gets a probability near zero |

Three causes, each a gap in the design and not a coding fault.

1. **Calibration starts too late.** Five burn-in sessions give fewer than 20 pooled cases on most seeds, and below 20 cases [07 §7.2](../07-siddhi-inference.md) passes the raw probability through. The raw probability is low by design (drift halved and capped), so for the first 20–30 sessions the platform states about 0.26 for events that happen about 0.47 of the time.
2. **The raw probability answers a different question from the one that is scored.** The simulation starts at the entry price at plan time. A case only enters the calibration set if price later reached the entry. On a day whose drift is unknown, reaching a stop-entry above the market is itself evidence about the day, and the model ignores it.
3. **Regime labels are hard.** Each fitted state gets exactly one label from thresholds on its estimated drift and volatility ([07 §3](../07-siddhi-inference.md)). The drift of a state is estimated from a few hundred days and its standard error is about 10 % a year, the same size as the band that separates Bull from Chop. When two fitted states get the same label, another label is left with probability zero.

Held-out seeds 1001–1020 stay held out. Everything below is developed and chosen on seeds 1–20 and reported once on the held-out seeds at the end. No threshold of [13](../13-testing-and-acceptance.md) changes.

---

## Part 1 — Calibration from the first case

**1a. Burn-in default 20 sessions.** `DEFAULT_BURN_IN_SESSIONS` 5 → 20. A probability model is not put in front of the user before it has a calibration set. The budget row of [02 §10](../02-architecture.md) becomes "burn-in, 20 sessions × 200 symbols ≤ 4 s"; measure it. The console's cap of 60 stays. The warm-up of WP-44 Part 3 must cover burn-in sessions as well (no minute bars kept beyond the features' retention).

**1b. Level correction below 20 cases.** The `Uncalibrated` row of 07 §7.2 becomes, for pooled count `0 < n < 20`:

```
δ0 = ȳ − mean_i(p_raw_i)          over the n pooled resolved cases
w0 = n / (n + k0)                  k0 = 20
p  = clip(p_raw + w0·δ0, 0.01, 0.99)       lo = p − 0.15, hi = p + 0.15, clipped
```

At `n = 0`, `p = p_raw` as now. The status stays `Uncalibrated` and the evidence carries `δ0`, `w0` and `n`. The playbook offsets of WP-44 Part 2 apply only once the pooled map is `Shrunk` or `Calibrated`.

Tests: simulated cases with `p_raw` 0.25 and a true rate of 0.50: after 10 cases the stated probability lies strictly between the two and the Brier score is lower than with `p_raw`; with `p_raw` equal to the true rate `|w0·δ0|` stays within sampling error; continuity is not required at `n = 20` but state the jump measured.

---

## Part 2 — The outcome given entry

A new entry model for the simulation of [07 §6.2](../07-siddhi-inference.md), selected by `siddhi.outcome_entry_model = "immediate" | "conditional"`. `immediate` is today's behaviour.

`conditional`:

1. **Day type per path.** The pairs are split among the day types in proportion to the day-type posterior at `as_of` (largest-remainder allocation, deterministic, so no random draw is spent). Both paths of an antithetic pair share a day type. A path of type *k* uses that type's drift `μ_s = η·σ_day·m_k′(s)/390`, with the cap of §6.2 applied per type. The mean over paths equals today's posterior-mean drift; what changes is that paths differ.
2. **Stage one, entry.** Paths start at the last close at `as_of`, not at the entry price. A path enters when it reaches the entry level from the side the price is on (above for a stop-entry buy, below for a limit buy), checked with the same Brownian-bridge rule, up to the plan's entry expiry. A path that does not reach it is `NotEntered`. If the price is already at or through the entry, every path enters at step 0 and the model reduces to `immediate`.
3. **Stage two, outcome.** From the entry step the barriers, horizon and time stop apply as the plan and the paper broker apply them ([08](../08-strategies-and-plans.md), [10 §3](../10-paper-execution.md)): the horizon counts from where the plan counts it, and the entry bar is treated as the broker treats it. State both choices in 07 with the section they follow.
4. **Result.** `OutcomeEstimate` gains `p_entry` (fraction of paths that entered). `p_target`, `p_stop`, `p_timeout` and every R statistic are **conditional on entry** and sum to one over entered paths. That is the event the calibration set and the sizing rule are about: risk exists only once entered.
5. **Thin support.** If fewer than 256 paths enter, the estimate falls back to `immediate`, `p_entry` is still reported, and the evidence says `low_entry_support`.

Tests: price at the entry gives the `immediate` numbers within three standard errors; Gaussian shocks, zero drift, one day type: `p_entry` agrees with the reflection-principle value `2·(1 − Φ(c/(σ√T)))` within three standard errors; two day types with opposite drifts and a long stop-entry: `P(target | entry)` is higher than with the posterior-mean drift; `p_entry` falls as the entry moves away; same inputs give the same output; the per-plan cost stays under the 4 ms / 8 ms rows of §6.3 with the entry window included.

**Which model is the default is decided by this rule, written before the measurement.** Run seeds 1–20 × 60 sessions × 200 symbols on the `standard` and the `hard` market with each entry model. `conditional` becomes the default if and only if the **raw** Brier score of `P(target)` over entered cases is lower on both markets and the timing rows hold. Otherwise `immediate` stays the default, `conditional` stays available, and the record says why. `η` and the cap are not changed: they express doubt about drift estimates on real data and are not to be fitted to the generator.

---

## Part 3 — Soft regime labels

Replace the one-label-per-state rule of 07 §3 with a membership row per fitted state, built from how well that state's parameters are known.

For fitted state *s* with return mean `μ_r`, return variance `var_r`, log-RV mean `μ_v`, and effective count `n_s = Σ_t γ_t(s)` from the last E-step (floor 1):

```
D     = 252·μ_r                         se_D  = 252·√(var_r / n_s)
lv    = μ_v/2 + ln√252                  se_lv = regime_label_vol_se         (default 0.10, log units)

p_stress = Φ((lv − ln stress_vol) / se_lv)
p_calm   = Φ((ln BULL_MAX_VOL − lv) / se_lv)
p_bear   = Φ((−band − D) / se_D)
p_bull   = Φ(( D − band) / se_D)

W[s][Stress] = p_stress
W[s][Bear]   = (1 − p_stress)·p_bear
W[s][Bull]   = (1 − p_stress)·p_bull·p_calm
W[s][Chop]   = 1 − the three above
```

- Label probabilities are `probs[l] = Σ_s α_s·W[s][l]`, then mixed with the uniform distribution: `probs ← (1 − ε)·probs + ε/4`, `ε = regime_prob_floor` (default 0.04, so no label is ever stated below 0.01). `state` is the label with the highest probability; `labels()` returns each state's highest-membership label for display. The same rule serves the close, the prediction and the intraday nowcast.
- `W` is recomputed at each refit. Both new settings are in `SiddhiConfig` and the config hash; `siddhi.version` rises by one.
- The truth report gains, for regime and for day type, a **climatology** reference: the accuracy and log loss of the constant forecast equal to the run's own truth frequencies. It is a reference line only (the model never sees it); "beats uniform" is a weak bar when one regime holds for almost half the days. Regime Brier score is added beside log loss.

Tests: a state whose drift is one standard error above the band gets Bull membership about 0.84 and Chop about 0.16 (given calm volatility); memberships are in [0, 1] and each row sums to one; with `n_s → ∞` and parameters away from the thresholds the rule reduces to the hard label; no stated probability is below `ε/4`; on the recovery test of the regime suite, log loss with soft labels is below log loss with hard labels and below `ln 4`.

Measurement on seeds 1–20: regime accuracy, log loss and Brier against uniform, persistence and climatology, before and after. If the log loss does not come below uniform, say so and record it as open; do not add a fitted temperature (the truth labels are not available to the model).

---

## After the three parts

- Repeat the default measurement of WP-32 (seeds 1..5 × 60 × 200) and the three-market table and `make null-market` of WP-44, since the outcome model may have changed what trades. The null-market bounds do not move.
- Run acceptance items A8 and A9 once on seeds 1001–1020 and state the results as they are, pass or fail.
- Re-pin the golden digests and record old and new values in [contract-changes.md](contract-changes.md).

## Architect decisions taken with this package

| Question from acceptance | Decision |
|---|---|
| A3 says 2 sessions but seed 7 has no setup before the third | A3 in [13](../13-testing-and-acceptance.md) reads "3 sessions". The item is about the chain running end to end, not about which day it starts |
| Lists stop at 500 rows | List endpoints take `offset` beside `limit` and return `total`; the console loads further pages (WP-46a for the API, WP-46c for the console) |
| A backtest from the API cannot keep events | `keep_events` on `POST /backtests` (WP-46a; the case runner needs it) |
| Regime probabilities | Still a model posterior, not a calibrated probability; the console wording stays |

## Record

`docs/plan/reports/wp-47.md` with the headings of AGENTS.md: the before-and-after tables of each part on seeds 1–20, the adoption decision of Part 2 with its two Brier scores per market, the held-out A8 and A9 figures, timings and memory. Update docs 03 (`p_entry`, new settings), 04, 07 (§3, §6.2, §7.2), 11, 13, the configuration guide, `config/siddhi.toml`, ADR 018 (entry-conditional outcome and soft regime labels) in the ADR index, the status board and the findings log.
