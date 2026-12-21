# 07 — SIDDHI inference

What the platform believes about the market at a point in time, and how sure it is. Five estimators, each an interpretable baseline with a known closed form or likelihood, each producing a distribution and not a single number:

| § | Estimator | Output | Crate |
|---|---|---|---|
| 2 | Volatility forecast | `VolForecast` | `siddhi-models` |
| 3 | Market regime | `MarketRegime` | `siddhi-models` |
| 4 | Intraday day-type hypotheses | five `PatternHypothesis` | `siddhi-patterns` |
| 5 | Multi-day episode hypotheses | six `PatternHypothesis` | `siddhi-patterns` |
| 6 | Outcome of a plan | `OutcomeEstimate` | `siddhi-models` |
| 7 | Calibration | `Prob` on everything above | `siddhi-models` |

Notation: sessions are indexed by *d*, minutes of the regular session by *t* = 1…390, session fraction `τ = t/390`. `Φ` is the standard normal distribution function.

## 1. Rules

1. **Filtered, never smoothed.** Every estimate at time *t* conditions on data released at or before *t*. Model parameters used on session *d* were fitted on sessions before *d*.
2. **Retrospective labels are a separate thing.** A full-day label (§4.4) exists only after the close and is used only to calibrate later sessions and to report.
3. **A probability is not calibrated until it has been checked.** Every probability carries `CalibrationStatus` and an interval (§7).
4. **Refits are scheduled and deterministic.** Models refit at session open on a fixed schedule from a warm start; no refit happens inside a session.
5. **Numerical features are the authority.** Nothing here reads a rendered chart.

## 2. Volatility forecast

**Inputs per symbol.** Daily close-to-close log return `r_d`; realised variance of the regular session from 78 five-minute log returns, `RV_d = Σ_j r²_{d,j}`; today's one-minute returns so far.

**EWMA** (RiskMetrics): `σ²_ewma,d+1 = λ·σ²_ewma,d + (1−λ)·r²_d`, `λ = 0.94`, seeded with the sample variance of the first 20 returns. This forecasts close-to-close variance. The open-to-close share `ρ_oc = clamp(mean(RV)/mean(r²), 0.5, 1.0)` over the available window converts it to a session variance.

**HAR-RV** (Corsi 2009), in logs, pooled across symbols with symbol fixed effects:

```
y_i,d = ln RV_i,d − ȳ_i                                   (ȳ_i = the symbol's mean log RV over the fit window)
y_i,d+1 = b_d·y_i,d + b_w·mean(y_i,d−4..d) + b_m·mean(y_i,d−21..d) + e
```

Fitted by ridge least squares on the 3×3 normal equations (`ridge = 1e-3` on the diagonal), on all symbol-days with 22 sessions of history, refitted every 5 sessions. With `s²` the residual variance, the forecast is `RV̂_i,d+1 = exp(ȳ_i + ŷ + s²/2)` (log-normal mean correction).

**Blend.** `σ²_day = w·RV̂ + (1−w)·ρ_oc·σ²_ewma`, with `w = 0.7` once the HAR fit has at least 30 sessions of the symbol and the pooled fit at least 2,000 rows; otherwise `w = 0` and `method = Ewma`.

**Seasonal profile.** `û_t`, the share of session variance in minute *t*: the cross-sectional and time average of `r²_{i,d,t} / Σ_t r²_{i,d,t}` over the last 20 sessions and all warm symbols, smoothed with a centred 15-minute mean and normalised to sum to 1. Until 5 sessions exist, the fixed prior `û_t ∝ 0.55 + 2.2·exp(−τ/0.06) + 0.9·exp(−(1−τ)/0.05)` is used.

**Intraday update.** Let `U_t = Σ_{s≤t} û_s` and `RV_sofar` today's realised variance from one-minute returns. `pace = RV_sofar / (σ²_day·U_t)`. Today's realised variance is informative in proportion to how much of the session has passed:

```
σ²_day,post = σ²_day · pace^κ(τ)          κ(τ) = τ / (τ + 0.25)
σ²_rem      = σ²_day,post · (1 − U_t)      σ²_min = σ²_day,post · û_{t+1}
```

`VolForecast` returns `sigma_day = √σ²_day,post`, `sigma_rem`, `sigma_min` and the annualised components. `rv_pace` in the feature set is `pace`.

## 3. Market regime

A four-state hidden Markov model on the benchmark's daily observations `y_d = (r_d, v_d)`, `r_d` the daily log return and `v_d = ln RV_d`.

**Model.** State `Z_d ∈ {1..4}`, transition matrix `A`, initial distribution `π`, and independent Gaussian emissions per state: `r | Z=k ~ N(μ_k, s²_k)`, `v | Z=k ~ N(m_k, q²_k)`.

**Fitting — regularised Baum–Welch.** Expectation–maximisation with the scaled forward–backward recursions (Rabiner 1989), maximising the posterior under weak priors:

- Transition rows: Dirichlet with `α_kk = 20`, `α_kj = 1` (a sticky prior; regimes last weeks, not days). M-step: `A_kj = (ξ_kj + α_kj − 1) / Σ_j(ξ_kj + α_kj − 1)`.
- Variances: floor at 5% of the pooled sample variance of each observation, and `s²_k ← (S_k + ν₀·s²_pool) / (N_k + ν₀)` with `ν₀ = 2`.
- Initialisation: sort sessions by `v`, cut into four equal groups, start each state from its group's moments; `A` from the prior mean. Later refits start from the previous parameters.
- Stop when the log posterior improves by less than `1e-6` or after 200 iterations.
- Window: all available benchmark history up to 750 sessions. Refit every 5 sessions.
- **State identity — soft labels (WP-47).** After each fit, states are ordered by `m_k` ascending. Each fitted state *s* gets a **membership row** `W[s]` over the four labels, built from how well its drift and volatility are known, instead of one label. With `μ_r = μ_s`, `var_r = s²_s`, `μ_v = m_s` and the effective count `n_s = Σ_t γ_t(s)` of the last E-step (floor 1):

```
D     = 252·μ_r                     se_D  = 252·√(var_r / n_s)
lv    = μ_v/2 + ln√252              se_lv = regime_label_vol_se          (default 0.10, log units)

p_stress = Φ((lv − ln regime_stress_vol) / se_lv)      p_calm = Φ((ln 0.18 − lv) / se_lv)
p_bear   = Φ((−regime_drift_band − D) / se_D)          p_bull = Φ((D − regime_drift_band) / se_D)

W[s][Stress] = p_stress
W[s][Bear]   = (1 − p_stress)·p_bear
W[s][Bull]   = (1 − p_stress)·p_bull·p_calm
W[s][Chop]   = 1 − the three above
```

  `Φ` is the standard normal distribution function (Abramowitz and Stegun 7.1.26, error < 1.5e-7). Rows lie in `[0, 1]` and sum to one. A zero standard error gives the earlier hard rule exactly (`Stress` if `vol ≥ 0.30`; otherwise `Bear` if `drift ≤ −0.08`; otherwise `Bull` if `drift ≥ +0.08` and `vol < 0.18` strictly; otherwise `Chop`), and so does `n_s → ∞` with parameters away from the thresholds. Why: a state's drift is estimated from a few hundred days with a standard error near 10 % a year, the same size as the band between Bull and Chop, and under hard labels two states sharing a label left another label at probability zero (log loss 6.97 on seeds 1–20). `W` is recomputed at each refit; `RegimeModel::labels()` returns each state's highest-membership label (first in Bull, Chop, Bear, Stress order on a tie) for display and `RegimeModel::membership()` the rows. Example: a calm state whose drift is one standard error above the band has Bull 0.841, Chop 0.157 and Bear 0.001.

**Filtering** (Hamilton 1989). At each session close: `α_d(k) ∝ b_k(y_d)·Σ_j α_{d−1}(j)·A_jk`, normalised. `MarketRegime.probs[l] = Σ_s α_d(s)·W[s][l]`, normalised, then mixed with the uniform distribution: `probs ← (1 − ε)·probs + ε/4`, `ε = regime_prob_floor` (default 0.04), so no label is ever stated below `ε/4 = 0.01`. `state` is the label with the highest probability. The same rule serves the close, the one-step prediction and the intraday nowcast. The floor is a fixed setting, not fitted: the truth labels are not available to the model, so no temperature is fitted either. `MarketRegime.probs` is a filtered model posterior, not a calibrated probability.

**Intraday nowcast.** At a scan at session fraction `τ ≥ 0.1` the prior is the one-step prediction `α_{d−1}·A`, updated with a partial-day observation: `r_sofar ~ N(μ_k·τ, s²_k·τ)` and `v_proj = ln(RV_sofar/U_t) ~ N(m_k, q²_k/τ)`. Before `τ = 0.1` the prediction alone is reported. This is an approximation and is labelled as a nowcast in the evidence.

`warm` is false until at least 120 sessions of benchmark history exist and one fit has converged; strategies treat a regime that is not warm as unknown and do not gate on it.

## 4. Intraday day-type hypotheses

### 4.1 The idea

Each day type is defined by the shape of its expected path, not by a threshold on an indicator. Let `x_t` be the symbol's cumulative log return from the open divided by the forecast `σ_day` (from the session-open forecast, fixed for the day so the scale does not move). Under day type *k* with shape parameters `θ`, `x` is modelled as a path with drift `m_k(τ; θ)` plus Brownian noise of variance `ν²` per session. The reference hypothesis is no drift.

By Girsanov's theorem the log likelihood ratio of "drift `m`" against "no drift", given the path observed up to `τ`, is

```
ℓ(τ; m) = (1/ν²) · [ ∫₀^τ m′(s) dx_s  −  ½ ∫₀^τ m′(s)² ds ]
```

which on the five-minute grid (Δ = 5/390, increments `Δx_j`) is the running sum

```
ℓ_j = ℓ_{j−1} + (1/ν²) · ( m′_j·Δx_j − ½·m′_j²·Δ )          m′_j = (m(τ_j) − m(τ_{j−1})) / Δ
```

One addition per template per bar. The classifier is a bank of matched filters with a principled way to combine them.

### 4.2 Template bank

| Day type | Template `m(τ; θ)` | Grid | Count |
|---|---|---|---|
| TrendUp | `A·τ` | `A ∈ {0.8, 1.4, 2.0, 2.8}` | 4 |
| TrendDown | `−A·τ` | same | 4 |
| SpikeFade | Linear to `A` at `τ_p`, linear to `ρA` at `τ_p + δ`, flat after | `A ∈ {1.2, 2.0, 3.0}`, `τ_p ∈ {0.05, 0.10, 0.18}`, `δ ∈ {0.25, 0.45}`, `ρ ∈ {0, 0.3}` | 36 |
| PlungeRecover | The mirror of SpikeFade | same | 36 |
| Range | `0` | — | 1 |

`ν = 0.85` by default.

### 4.3 Posterior

With class prior `π_k`, uniform weights over the `n_k` templates of a class, and temperature `T`:

```
L_k(τ) = (1/n_k) · Σ_θ exp( ℓ(τ; m_k,θ) / T )
p_raw(k | path to τ) = π_k·L_k / Σ_c π_c·L_c
```

- **Temperature** `T` (default 1.5 until fitted) flattens the posterior to account for what the noise model leaves out — fat tails, clustering, jumps. It is fitted at session open by minimising the log loss of the 11:00 posterior against the retrospective labels of all earlier sessions (a one-dimensional golden-section search on `[0.5, 6]`); this is temperature scaling (Guo et al. 2017). Until 200 labelled symbol-days exist the default is used and the status is `Uncalibrated`; afterwards `Calibrated`, with `n` the number of labelled symbol-days.
- **Prior** `π_k`: the frequency of each retrospective label over the last 60 sessions across the universe, with five pseudo-counts per class.
- **Interval.** `lo`/`hi` for a class come from the spread of the same posterior computed at `T/1.5` and `1.5·T`, widened to at least ±0.05.
- Computed with the log-sum-exp trick; the sums are per symbol, reset at the open.

**Evidence** attached to each hypothesis: the best-fitting template's parameters (`template.amplitude`, `template.peak_tau`, …) and log likelihood ratio, then the supporting features with their values: `ret_open/σ_day`, `range_pos`, `hod_age_min` or `lod_age_min`, `vwap_dist_atr`, `above_vwap_frac`, `efficiency_30m`, `rvol_tod`. Weights are zero (informational); the probability comes from the likelihood.

**Posterior-mean drift.** For use in §6, the expected remaining drift path is `m̄′(s) = Σ_k Σ_θ w_k,θ·m′_k,θ(s)` for `s > τ`, where `w` are the normalised template weights. It is in units of `σ_day` per session.

### 4.4 Retrospective labeller

After the close, each symbol-day gets one label from its completed path. With `o, h, l, c` the session's prices, `R = h − l`, `u = (c − o)/(σ_day·o)`, `pos = (c − l)/R`, `t_h`, `t_l` the minutes of the high and low, and `E` the Kaufman efficiency ratio of five-minute closes over the session:

| Label | Rule (first match wins) |
|---|---|
| SpikeFade | `t_h ≤ 90` and `(h − o)/(σ_day·o) ≥ 1.0` and `c ≤ o + 0.4·(h − o)` |
| PlungeRecover | `t_l ≤ 90` and `(o − l)/(σ_day·o) ≥ 1.0` and `c ≥ o − 0.4·(o − l)` |
| TrendUp | `u ≥ 0.8` and `pos ≥ 0.70` and `E ≥ 0.25` |
| TrendDown | `u ≤ −0.8` and `pos ≤ 0.30` and `E ≥ 0.25` |
| Range | otherwise |

On 5-minute bars, `t_h` (`t_l`) is the minute from the open to the open of the first bar holding the high (low), and `E` runs over the open followed by every 5-minute close. The labeller is deterministic, uses only the completed session, and is itself scored against the generator's truth in the truth report so its error is known.

## 5. Multi-day episode hypotheses

A transparent score per episode from daily features (as of the previous close) and, for two of them, today's intraday evidence. `ramp(x; lo, hi)` is the clamped linear map to 0–1. `score_k = Σ w·ramp(…)`; `p_raw = softmax(4·score)` over the six episodes, with Neutral's score fixed at 0.35.

| Episode | Components (weight) |
|---|---|
| Rally | `ramp(ret_5d/(hv·√5); 0.5, 2.5)` (0.35), `ramp(up_streak; 1, 4)` (0.15), `ramp(sma20_slope; 0, 1.5)` (0.20), `close > sma20` (0.15), `ramp(adx14; 18, 35)` (0.15) |
| Selloff | The mirror: negative `ret_5d`, `down_streak`, negative slope, `close < sma20`, ADX |
| BlowOff | `ramp(ret_20d/(hv·√20); 1.5, 4)` (0.30), `ramp(up_streak; 3, 6)` (0.15), `ramp(dist_high20; −0.03, 0)` (0.10), `ramp(gap_pct/σ_day; 0.5, 2)` (0.15), today's `p(SpikeFade)` (0.30) |
| Bottom | `ramp(−ret_20d/(hv·√20); 1, 3)` (0.30), `ramp(−ret_5d/(hv·√5); −0.5, 0.5)` reversed so a flat or rising week scores high (0.20), `ramp(bb_pctb; 0.1, 0.5)` (0.20), today's `p(PlungeRecover) + p(TrendUp)` (0.30) |
| Consolidation | `ramp(1 − bb_width_pctile; 0.5, 0.9)` (0.35), `squeeze_on` (0.20), `ramp(1.5 − range10_pct/(atr_pct·√10); 0, 1)` (0.25), `ramp(25 − adx14; 0, 12)` (0.20) |

`hv` is `hv20_cc/√252` (daily). Missing components drop out with weights renormalised and are marked in the evidence. Status is `Uncalibrated` in Phase 1; the truth report measures how good these are. A trained replacement is Phase 5 work.

## 6. Outcome of a plan

For a long plan with entry `E`, stop `S < E`, first target `G > E` and horizon `H` minutes, the log distances are `a = ln(G/E)`, `b = ln(E/S)`.

### 6.1 Closed form (reference and fallback)

For log price following Brownian motion with constant drift `μ` and variance `σ²` per minute, with no horizon, the probability of reaching `a` before `−b` is

```
P = (1 − e^{2μb/σ²}) / (e^{−2μa/σ²} − e^{2μb/σ²})          and  P → b/(a + b)  as  μ → 0
```

(from the scale function `s(x) = e^{−2μx/σ²}`). Use the limit when `|μ|·(a+b)/σ² < 1e-8`. This is the oracle for testing the simulation and the result when `method = Analytic`.

### 6.2 Simulation (default)

- **Paths.** 2,048 antithetic pairs (4,096 paths), one-minute steps from the minute after `as_of` for `H` minutes or to the plan's time stop, whichever is first.
- **Volatility.** `σ_s = √(σ²_day,post·û_s)` for each future minute `s` (§2).
- **Drift.** `μ_s = η·σ_day·m̄′(s)/390`, the posterior-mean drift of §4.3 shrunk by `η = 0.5`. Drift estimates are the fragile input, so they are halved and capped: `|Σ_s μ_s| ≤ 0.75·√(Σ_s σ²_s)`.
- **Shocks.** Unit-variance Student-t(5).
- **Barrier check inside a step.** For a step from `x₀` to `x₁` with both below `a`, the probability that the path touched `a` in between is `exp(−2(a−x₀)(a−x₁)/σ²_s)` (Brownian bridge); likewise for `−b`. One uniform draw per barrier decides. If both are touched in one step, the stop is taken first.
- **Outcome in R.** Target: `(G − E)/(E − S)`. Stop: `−1 − slip`, with `slip` the stop slippage of the cost model in R. Timeout: `(P_H − E)/(E − S)`.
- **Random stream.** `rng(seed, OUTCOME, symbol, as_of ⊕ strategy hash)` — the derivation of `artha_core::rng` (tag `rng::tag::OUTCOME` = 7), so the estimate is reproducible and independent of evaluation order.

Returned: `p_target` (raw), `p_stop`, `p_timeout`, mean and quantiles of R, median and 95th percentile of adverse excursion in R, `drift_used = Σμ_s`, `sigma_used = √Σσ²_s`, and `p_entry` (below; absent under `immediate`).

**Entry model (WP-47).** `siddhi.outcome_entry_model` selects how the paths meet the entry. **`immediate` (the default)** is everything above: the paths start at the entry price at plan time, so the estimate answers "what happens if the plan is in now". **`conditional`** answers the question the calibration set scores — what happens *given that* the entry fills:

1. **Day type per path.** The pairs are split among the five intraday day types in proportion to the day-type posterior at `as_of` by largest remainder (ties to the lower type index, so no random draw is spent). Both paths of a pair share a type. A path of type *k* uses that type's own drift path `m_k′(s)` (`DayTypePosterior.type_drift_paths`, the within-type template mix of §4.3; their posterior-weighted sum is `drift_path`), with `μ_s = η·σ_day·m_k′(s)/390` and the cap applied **per type**. `drift_used` is the pair-weighted mean of the per-type sums. If the type paths are missing the paths all use the request's own drift.
2. **Stage one, entry.** Paths start at the last close at `as_of` (`ref_px` of the plan). A path enters when it reaches the entry from the side the price is on — a rise for a stop-limit buy (`EntryKind::Rise`), a fall for a limit buy (`Fall`) — checked at each minute end and inside the minute by the same Brownian-bridge rule, during the first `expiry − created` minutes. A path still waiting when the window closes is `NotEntered`. A market entry, or a price already at or through the entry, makes every path enter at step 0: the model is then `immediate` exactly, with `p_entry = 1`.
3. **Stage two, outcome.** From the entry the barriers apply in log distance from the entry price. **Horizon:** the paths run to the same end as under `immediate` — `H` minutes from `as_of` or the plan's time stop, both clock times counted from plan time as the plan counts them ([08](08-strategies-and-plans.md)), so a late entry has less time left. **Entry bar:** as the paper broker treats it ([10 §3.5](10-paper-execution.md) rules 2 and 3), within the minute the entry fills the stop can still be hit after the entry (bridge from the entry level to the minute's close), the target cannot.
4. **Result.** `p_entry` is the fraction of paths that entered. `p_target`, `p_stop`, `p_timeout` and every R statistic are conditional on entry and sum to one over entered paths; `se` is the ratio-estimator standard error over pairs.
5. **Thin support.** Below 256 entered paths (`MIN_ENTERED_PATHS`) the estimate falls back to `immediate`, still reports the measured `p_entry`, and the plan's evidence carries `outcome.low_entry_support = 1`.

The propose stage builds the entry stage only when `outcome_method = MonteCarlo`; the closed form ignores the setting (`p_entry` absent). **Adoption rule, written before the measurement:** `conditional` becomes the default if and only if the raw Brier score of `P(target)` over entered cases is lower on both the `standard` and the `hard` market (seeds 1–20 × 60 sessions × 200 symbols) and the timing rows of §6.3 hold. Measured: standard 0.280541 (immediate, 1,366 cases) against 0.279805 (conditional, 1,370); hard 0.213397 against 0.213803 (254 each). Conditional is not lower on the hard market, so **`immediate` stays the default** and `conditional` stays available. Mean `p_entry` was about 0.97 (standard) and 0.96 (hard): most entries are close to the price at plan time, which is why the two models differ little ([WP-47 record](plan/reports/wp-47.md)). `η` and the cap are unchanged: they express doubt about drift estimates on real data and are not fitted to the generator.

`exp_r_net = exp_r_gross − est_cost_per_share/(E − S)`. `exp_r_net_lo` is recomputed with `p_target.lo` in place of `p_target.p`, moving the difference in probability mass to the stop outcome. `r2_net_lo` is the second moment `E[R_net²]` of the same reweighted distribution, costs subtracted from every outcome: `lo·(R_target − c)² + (p_stop + raw − lo)·(R_stop − c)² + p_timeout·E[(R_timeout − c)²]`, the last term from the timed-out paths (zero for the closed form, which has no timeouts). Sizing uses the ratio of the two ([09 §4.1](09-portfolio-and-risk.md)).

### 6.3 Tests

- Simulation with Gaussian shocks, constant `σ`, constant `μ`, long horizon agrees with §6.1 within three standard errors over a grid of `(μ, a, b)`.
- Monotonicity: `p_target` falls as the target moves away, rises as the stop moves away, rises with `μ`.
- `p_target + p_stop + p_timeout = 1`.
- Same inputs → same output; the per-plan cost is under 4 ms for horizons up to 120 minutes and under 8 ms for a full session (390 minutes), for both entry models with the entry window included. The scan budget of [02 §10](02-architecture.md) is what binds.
- Conditional entry model (WP-47): price at the entry gives the `immediate` numbers; with Gaussian shocks, zero drift and one type, `p_entry` agrees with the reflection-principle value `2·(1 − Φ(c/(σ√T)))` within three standard errors; with two opposite day types and a long stop-entry, `P(target | entry)` is above the value with the posterior-mean drift; `p_entry` falls as the entry moves away; thin support falls back with `low_entry_support`.

## 7. Calibration

### 7.1 Resolved cases

Every plan, real or shadow ([08 §3.1](08-strategies-and-plans.md)), is tracked to an outcome whether or not it was funded ("shadow resolution", [10 §6](10-paper-execution.md)): `Target`, `Stop`, `Timeout` or `NotEntered`. The calibration set at session *d* is every plan, real or shadow, that entered and was resolved before *d* opened — burn-in sessions included ([11 §8](11-evaluation-and-backtest.md)). Shadow plans are the well-formed setups that failed the edge rule or the per-scan cap, so the set is not selected by the edge rule, and the map has support over the whole range of `p_raw`; this gives many more cases than funded trades and avoids selecting on the risk gate's choices. A superseded shadow plan is never resolved and never enters the set.

### 7.2 Map for P(target)

Isotonic regression of the outcome (1 for `Target`, else 0) on `p_raw` by the pool-adjacent-violators algorithm, giving a non-decreasing step function. One map per strategy with at least `n_cal` cases, otherwise the pooled map, moved by the strategy's offset (below).

| Resolved cases `n` | Status | Probability used |
|---|---|---|
| `n < 20` | `Uncalibrated` | `p = clip(p_raw + w₀·δ₀, 0.01, 0.99)` (level correction below; `p = p_raw` at `n = 0`); `lo = p − 0.15`, `hi = p + 0.15`, clipped to `[0.01, 0.99]` |
| `20 ≤ n < n_cal` (default 100) | `Shrunk` | `p = (n·iso(p_raw) + k·p̄) / (n + k)`, `k = 50`, `p̄` the overall frequency; interval as below, then widened by `√(n_cal/n)` |
| `n ≥ n_cal` | `Calibrated` | `p = iso(p_raw)`; `lo`/`hi` the 90% Wilson interval of the frequency in the isotonic block containing `p_raw`, with blocks merged until each holds at least 20 cases |

Wilson interval for `x` successes in `m` trials at `z = 1.645`:

```
centre = (x + z²/2) / (m + z²)        half = z·√( x(m−x)/m + z²/4 ) / (m + z²)
```

**Level correction below 20 cases (WP-47).** The raw probability is low by design (drift halved and capped), so passing it through unchanged stated about 0.26 for events that happened about 0.47 of the time. While the pooled map has `0 < n < cal_min_cases` cases:

```
δ₀ = ȳ − mean_i clamp(p_raw_i, 0.01, 0.99)      over the n pooled resolved cases (ȳ their target rate)
w₀ = n / (n + k₀),  k₀ = 20                        (LEVEL_PRIOR_CASES)
p  = clip(p_raw + w₀·δ₀, 0.01, 0.99)             lo = p − 0.15, hi = p + 0.15, clipped to [0.01, 0.99]
```

The status stays `Uncalibrated` and `Prob.n` is the pooled count. `Calibrator::level()` returns `LevelCorrection { n, delta, weight }`, and a plan whose probability used it carries the evidence `calibration.level_delta`, `calibration.level_weight` and `calibration.level_n`. The correction is fitted at session open with the maps and frozen for the session. It is not continuous at `n = 20`: with the test's cases (`p_raw = 0.25`, true rate 0.5) `n = 19` states 0.3846 and `n = 20` (`Shrunk`) states 0.5000, a jump of +0.1154; the `Shrunk` map pulls towards `p̄` with `k = 50`, which the level correction does not imitate. With `p_raw` equal to the true rate the measured mean shift over many samples is −0.0008.

**Playbook offsets (WP-44).** A strategy with `0 < n_s < n_cal` cases of its own does not get its own map, but what is known about it is used through an empirical-Bayes offset on the pooled map:

```
δ_s = ȳ_s − mean over the strategy's cases of p_pool(p_raw_i)     (ȳ_s: its observed target rate)
w_s = n_s / (n_s + k),  k = 50                                     (OFFSET_PRIOR_CASES)
p   = clip( p_pool(p_raw) + w_s·δ_s , 0.01, 0.99 )                 (OFFSET_CLIP)
```

- `p_pool` is the pooled probability as the table above states it: `iso(p_raw)` when the pooled map is `Calibrated`, the shrunk value when it is `Shrunk`. Against the shrunk value a lone strategy's offset is exactly 0, because the shrunk map keeps the mean of its cases.
- The interval is the pooled one (Wilson, with the `Shrunk` widening where it applies), shifted by the same amount as `p` and widened by `(1 − w_s)·|δ_s|` on each side, then clipped to `[0, 1]` and to contain `p`: an offset that is not yet trusted is uncertainty. With few cases this widening dominates: at `n_s = 5` and `|δ_s| = 0.4` it is 0.36 on each side, so `exp_r_net_lo` falls and Kelly sizing gives zero until the strategy has more cases.
- The status and `Prob.n` stay the pooled ones.
- No offset is fitted while the pooled map is `Uncalibrated` (fewer than 20 pooled cases), for a strategy with no case, or for one with `n_s ≥ n_cal` (its own map is used).
- Offsets are fitted at session open with the maps (`Calibrator::fit`, the same cases) and frozen for the session; `Calibrator::offsets()` lists them.
- The calibration report of a run ([11 §6](11-evaluation-and-backtest.md)) shows `n`, `offset_delta` and `offset_weight` per strategy: the end-of-run offsets against an isotonic map of the outcome on `p_raw` fitted to all the report's cases (no shrinkage), i.e. what a calibrator fitted on those cases would use.

Measured on the default backtest (5 seeds × 60 sessions × 200 symbols, standard market, report over every entered case including burn-in), Brier skill per playbook before → after: `orb_long` (18 cases) −0.198 → −0.198; `plunge_reclaim_long` (12) −0.083 → −0.098; `power_hour_long` (180 → 178) +0.025 → +0.020; `range_break_long` (113) −0.202 → −0.170; all cases −0.028 → −0.021 ([WP-44 record](plan/reports/wp-44.md)).

Maps and offsets are fitted at session open and frozen for the session.

### 7.3 Scores

For a set of resolved cases with stated `p_i` and outcomes `y_i`:

- Brier score `B = mean((p_i − y_i)²)`; baseline `B₀ = p̄(1 − p̄)`; skill `1 − B/B₀`.
- Log loss `−mean(y·ln p + (1−y)·ln(1−p))` with `p` clipped to `[1e-6, 1−1e-6]`; baseline with `p̄`.
- Reliability table over ten equal-width bins: count, mean stated, observed frequency, Wilson interval; expected calibration error `Σ (n_b/n)·|stated_b − observed_b|`.
- For multi-class posteriors: multi-class log loss and top-1 accuracy against the retrospective labels, at 10:00, 11:00, 13:00 and 15:00.
- Multi-class Brier score `mean Σ_l (p_l − 1[l = truth])²` (uniform over four classes: 0.75), used for the regime beside log loss (WP-47).
- **Climatology reference (WP-47):** the constant forecast equal to the run's own truth frequencies, scored with the same accuracy, log loss and Brier. It is a reference line only — the model never sees it — because "beats uniform" is a weak bar when one regime holds for almost half the days.

The calibration life cycle as an animated flow.

![Animated flow of calibration: burn-in and resolved cases move a probability from uncalibrated to shrunk to calibrated, with playbook offsets, before P(target) is used for the edge rule and sizing](assets/flows/calibration-life.svg#gh-light-mode-only)
![Animated flow of calibration: burn-in and resolved cases move a probability from uncalibrated to shrunk to calibrated, with playbook offsets, before P(target) is used for the edge rule and sizing](assets/flows/calibration-life.dark.svg#gh-dark-mode-only)

## 8. Public surface

```rust
// siddhi-models
pub struct VolModel;       // per-universe state: EWMA per symbol, HAR coefficients, seasonal profile
impl VolModel {
    pub fn new(cfg: &SiddhiConfig, n_symbols: usize) -> Self;
    pub fn warm_up(&mut self, daily_returns: &[Vec<f64>], daily_rv: &[Vec<f64>], minute_sq_returns: &[Vec<Vec<f64>>]);
    pub fn on_session_open(&mut self, sessions_done: u32);                     // scheduled refits
    pub fn on_session_close(&mut self, sym: SymbolId, ret_cc: f64, rv: f64, minute_sq_returns: &[f64]);
    pub fn forecast_open(&self, sym: SymbolId) -> Option<f64>;                 // σ_day at the open
    pub fn forecast(&self, sym: SymbolId, minute: u16, rv_sofar: f64) -> Option<VolForecast>;
    pub fn seasonal(&self) -> &[f64];                                          // û, length 390
    pub fn cum_share(&self, minute: u16) -> f64;                               // U_t
}
pub struct RegimeModel;
impl RegimeModel {
    pub fn new(cfg: &SiddhiConfig) -> Self;
    pub fn warm_up(&mut self, history: &[(f64, f64)]);                         // (return, ln RV) per session
    pub fn on_session_open(&mut self, sessions_done: u32);                     // scheduled refit
    pub fn on_session_close(&mut self, ret: f64, ln_rv: f64, as_of: Ts) -> MarketRegime;
    pub fn nowcast(&self, ret_sofar: f64, rv_sofar: f64, frac: f64, cum_share: f64, as_of: Ts) -> MarketRegime;
    pub fn labels(&self) -> &[RegimeState];                                  // top label per state
    pub fn membership(&self) -> &[[f64; 4]];                                 // W, §3 (WP-47)
}
pub mod regime { pub fn membership(s: StateParams, rule: LabelRule) -> [f64; 4]; pub fn label_probs(alpha: &[f64], w: &[[f64; 4]], floor: f64) -> [f64; 4]; pub fn norm_cdf(x: f64) -> f64; }
pub fn barrier_prob_analytic(mu: f64, sigma: f64, a: f64, b: f64) -> f64;
pub fn simulate_outcome(req: &OutcomeRequest, key: &RngKey) -> Result<RawOutcome, ModelError>;
pub struct EntryStage<'a> { pub last_px: f64, pub kind: EntryKind, pub window_min: u32, pub weights: [f64; 5], pub type_paths: &'a [Vec<f64>] } // §6.2, WP-47
pub enum EntryKind { Rise, Fall, AtMarket }
pub const MIN_ENTERED_PATHS: u32 = 256;
pub fn allocate_pairs(weights: &[f64], pairs: u32) -> Vec<u32>;              // largest remainder
pub fn estimate_outcome(req: &OutcomeRequest, method: OutcomeMethod, key: &RngKey) -> Result<RawOutcome, ModelError>;
pub fn finish_estimate(raw: &RawOutcome, p_target: Prob, est_cost_per_share: f64, risk_per_share: f64) -> OutcomeEstimate;
pub struct Calibrator;     // isotonic maps per strategy + pooled, playbook offsets; temperature for day types
impl Calibrator {
    pub fn fit(cfg: &SiddhiConfig, cases: &[CalCase]) -> Self;
    pub fn calibrate(&self, strategy: &str, p_raw: f64) -> Prob;
    pub fn offsets(&self) -> &BTreeMap<String, PlaybookOffset>;   // WP-44
    pub fn level(&self) -> Option<LevelCorrection>;               // WP-47, below 20 pooled cases
}
pub struct LevelCorrection { pub n: u32, pub delta: f64, pub weight: f64 }  // §7.2
pub const LEVEL_PRIOR_CASES: f64 = 20.0;
pub struct PlaybookOffset { pub n: u32, pub delta: f64, pub weight: f64 }   // §7.2
pub const OFFSET_PRIOR_CASES: f64 = 50.0;
pub const OFFSET_CLIP: (f64, f64) = (0.01, 0.99);
pub fn isotonic_fit(pairs: &mut [(f64, f64)]) -> IsotonicMap;
pub fn wilson(x: u32, m: u32, z: f64) -> (f64, f64);
pub fn fit_day_temperature(n_labelled: u32, default_t: f64, loss: impl Fn(f64) -> f64) -> TemperatureFit;
pub fn brier(..) / log_loss(..) / reliability(..) / multiclass_log_loss(..) / top1_accuracy(..);

// siddhi-patterns
pub struct DayTypeFilter;  // one per symbol; holds the running log likelihood ratios
impl DayTypeFilter {
    pub fn reset(&mut self, sigma_day_open: f64, open_px: f64);
    pub fn on_bar_5m(&mut self, close: f64, minute: u16) -> bool;          // minute at the bar's close: 5…390
    pub fn posterior(&self, prior: &[f64; 5], temperature: f64, as_of: Ts) -> DayTypePosterior; // probabilities, best templates, mean drift path
}
pub fn label_day(session_5m: &[Bar], sigma_day: f64) -> PatternKind;
pub fn episode_scores(daily: &DailyFeatures, intraday: &IntradayFeatures, day_type: Option<&DayTypePosterior>, sigma_day: f64) -> Vec<PatternHypothesis>;
pub fn day_type_hypotheses(post: &DayTypePosterior, intraday: &IntradayFeatures, sigma_day: f64) -> Vec<PatternHypothesis>; // evidence of §4.3
pub fn pump_risk(info: &SymbolInfo, f: &FeatureSet) -> PumpRisk;               // doc 06 §6.4
```

Exact signatures may be refined by the package builder; the names and responsibilities are fixed.

**How `siddhi-models` reads this page** (WP-12):

- *Volatility.* Per-symbol windows hold the last 250 sessions (EWMA open-to-close share and HAR). `ȳ_i` is the mean of the symbol's current window. HAR enters the blend when the pooled fit has ≥ 2,000 rows and the symbol contributed ≥ 30 rows. Sessions with `RV ≤ 0` are left out of the HAR history; only full 390-minute sessions of symbols with a seeded EWMA enter the seasonal profile. `pace` is clamped to `[0.1, 10]` before `pace^κ` (a guard against a zero or huge early `RV_sofar`).
- *Regime.* Refits run in `RegimeModel::on_session_open` and start once 120 sessions exist. Before the first fit the probabilities are uniform and the state is `Chop`. `HmmFit.occupancy` holds `n_s` (Σγ of the final E-step, in the sorted state order) for the soft labels; if the forward pass and the membership rows ever disagree in length the probabilities are uniform.
- *Outcome.* `OutcomeRequest` carries side, prices, horizon, the minute of `as_of`, the seasonal profile and `σ²_day,post`, and the drift path of `DayTypePosterior.drift_path` (one value per remaining five-minute step in units of the session-open `σ_day`, spread evenly over its minutes). Shorts are simulated as mirrored longs. The horizon is cut at the regular close. Student-t(ν) shocks with integer ν ≤ 30 come from an inverse-CDF table (exact tails, interpolation error < 1e-6); bridge uniforms are 32-bit and drawn only when `2d₀d₁/σ² < 30`. `exp_r_gross` uses the calibrated `p_target.p` with the difference to the raw probability moved to the stop outcome, exactly as `exp_r_net_lo` does with `p_target.lo`. The analytic method has no horizon (`p_timeout = 0`) and does not estimate adverse excursion (reported as 0).
- *Calibration.* A strategy uses its own map once it has `n_cal` cases, otherwise the pooled map. In `Shrunk`, the Wilson half-widths are moved to the shrunk `p` and multiplied by `√(n_cal/n)`. In every status the interval is widened where needed so that `lo ≤ p ≤ hi`.

## 9. Configuration (in `artha-core`)

```rust
pub struct SiddhiConfig {
    pub version: u32,                 // 2 (WP-47) — also reported as model_version
    pub ewma_lambda: f64,             // 0.94
    pub har_weight: f64,              // 0.7
    pub har_refit_every: u32,         // 5
    pub pace_tau0: f64,               // 0.25
    pub regime_refit_every: u32,      // 5
    pub regime_window: u32,           // 750
    pub regime_sticky_alpha: f64,     // 20.0
    pub regime_stress_vol: f64,       // 0.30
    pub regime_drift_band: f64,       // 0.08
    pub regime_label_vol_se: f64,     // 0.10  (se of log vol for soft labels, §3; WP-47)
    pub regime_prob_floor: f64,       // 0.04  (ε, §3; WP-47)
    pub day_noise: f64,               // 0.85  (ν)
    pub day_temperature: f64,         // 1.5   (default T)
    pub day_prior_sessions: u32,      // 60
    pub outcome_method: OutcomeMethod,// MonteCarlo
    pub outcome_entry_model: OutcomeEntryModel, // Immediate ("immediate" | "conditional", §6.2; WP-47)
    pub outcome_pairs: u32,           // 2048
    pub outcome_t_dof: f64,           // 5.0
    pub drift_shrink: f64,            // 0.5   (η)
    pub drift_cap: f64,               // 0.75
    pub cal_min_cases: u32,           // 20
    pub cal_full_cases: u32,          // 100   (n_cal)
    pub cal_shrink_k: f64,            // 50.0
    pub cal_block_min: u32,           // 20
}
```

## 10. Later work (Phase 5), in the order it is likely to pay

1. Realised-volatility refinements: HAR with jump and semivariance terms; realised kernels for noisier data.
2. GARCH-family conditional variance (GJR, component GARCH) as a challenger to HAR on daily data.
3. Online change-point detection (Adams and MacKay 2007) alongside the regime model.
4. A trained multi-class model (gradient boosting) on the same prefix features, as a challenger to the template bank, with purged and embargoed validation (López de Prado 2018).
5. Conformal prediction intervals for return quantiles (Romano, Patterson and Candès 2019).
6. Particle filters for a stochastic-volatility state; Heston and jump-diffusion calibration once options data exists.
7. Risk-constrained allocation by stochastic optimisation; sequential policies as research only.

A challenger replaces a baseline only after it wins on held-out seeds and then on recorded real data, under the gates of [13](13-testing-and-gates.md).

## References

- Adams, R. and MacKay, D. (2007). Bayesian online changepoint detection. arXiv:0710.3742.
- Andersen, T., Bollerslev, T., Diebold, F. and Labys, P. (2003). Modeling and forecasting realized volatility. *Econometrica* 71.
- Barlow, R., Bartholomew, D., Bremner, J. and Brunk, H. (1972). *Statistical Inference under Order Restrictions*. Wiley. (pool-adjacent-violators)
- Brier, G. (1950). Verification of forecasts expressed in terms of probability. *Monthly Weather Review* 78.
- Corsi, F. (2009). A simple approximate long-memory model of realized volatility. *Journal of Financial Econometrics* 7.
- Guo, C., Pleiss, G., Sun, Y. and Weinberger, K. (2017). On calibration of modern neural networks. *ICML*.
- Hamilton, J. (1989). A new approach to the economic analysis of nonstationary time series and the business cycle. *Econometrica* 57.
- J.P. Morgan/Reuters (1996). *RiskMetrics — Technical Document*, 4th edition.
- Karatzas, I. and Shreve, S. (1991). *Brownian Motion and Stochastic Calculus*. Springer. (Girsanov's theorem; exit probabilities)
- López de Prado, M. (2018). *Advances in Financial Machine Learning*. Wiley.
- Rabiner, L. (1989). A tutorial on hidden Markov models and selected applications in speech recognition. *Proceedings of the IEEE* 77.
- Romano, Y., Patterson, E. and Candès, E. (2019). Conformalized quantile regression. *NeurIPS*.
- Wilson, E. (1927). Probable inference, the law of succession, and statistical inference. *Journal of the American Statistical Association* 22.
- Zadrozny, B. and Elkan, C. (2002). Transforming classifier scores into accurate multiclass probability estimates. *KDD*. (isotonic calibration)
