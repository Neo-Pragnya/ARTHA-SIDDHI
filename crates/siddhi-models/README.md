# siddhi-models

Volatility forecasts, the market regime model, plan outcome probabilities, calibration and scores (docs/07 §2, §3, §6, §7). Pure: no I/O, no clock.

## Public surface

| Item | What it does |
|---|---|
| `VolModel` (`vol`) | EWMA per symbol, pooled log HAR (ridge 3×3 normal equations, refit every `har_refit_every`), seasonal profile `û` (prior until 5 sessions), intraday pace update. `new`, `warm_up`, `on_session_open`, `on_session_close`, `forecast_open`, `forecast`, `seasonal`, `cum_share`. |
| `fit_har`, `HarFit`, `pace`, `prior_seasonal` | The pieces of the forecast, usable alone. |
| `RegimeModel` (`regime`) | Four-state Gaussian HMM on `(r, ln RV)`: `warm_up`, `on_session_open` (scheduled refit), `on_session_close` (Hamilton filter), `nowcast`, `current`; soft labels (WP-47): `membership()` gives each state's row over Bull, Chop, Bear, Stress, `labels()` each state's top label, and the probabilities are `Σ α·W` mixed with uniform by `regime_prob_floor`. |
| `regime::{membership, label_probs, top_label, norm_cdf, StateParams, LabelRule}` | The soft-label rule of docs/07 §3, usable alone. |
| `GaussianHmm`, `HmmPrior`, `HmmFit` | K-state HMM, regularised Baum–Welch with scaled forward–backward (log emissions, max-subtracted), filter; `HmmFit.occupancy` is `n_s = Σγ` of the final E-step. |
| `OutcomeRequest`, `VolInput`, `DriftInput`, `Shocks` | One plan at one time: prices, horizon, minute, seasonal or constant volatility, posterior drift path (5-minute steps in `σ_day`, spread evenly over minutes, shrunk and capped). |
| `simulate_outcome`, `outcome_analytic`, `estimate_outcome` | Raw outcome (`RawOutcome`) by simulation or closed form. With `OutcomeRequest.entry_stage = Some(EntryStage)` the simulation uses the conditional entry model (docs/07 §6.2, WP-47): paths from the last close, one day type per antithetic pair (`allocate_pairs`, largest remainder), scored over entered paths, `RawOutcome.p_entry`; below `MIN_ENTERED_PATHS` (256) entered paths it falls back to `immediate` and sets `low_entry_support`. |
| `barrier_prob_analytic` | Closed-form `P(+a before −b)` for Brownian motion with drift, overflow-free. |
| `finish_estimate`, `expected_r` | Contract `OutcomeEstimate` from a raw outcome, calibrated `Prob` and cost per share. |
| `LevelCorrection`, `LEVEL_PRIOR_CASES` | Below `cal_min_cases` pooled cases: `p = clip(p_raw + w₀·δ₀, 0.01, 0.99)`, `w₀ = n/(n + 20)`, status `Uncalibrated` (WP-47); `Calibrator::level()`. |
| `Calibrator`, `CalCase`, `PlaybookOffset` | Pooled and per-strategy isotonic maps; `calibrate(strategy, p_raw) -> Prob` with the three statuses; playbook offsets for strategies with `0 < n_s < cal_full_cases` (`p = clip(p_pool + w·δ, 0.01, 0.99)`, `w = n_s/(n_s + 50)`, interval shifted and widened by `(1 − w)·|δ|`, status and `n` pooled; `offsets()`; docs/07 §7.2, WP-44); day-type temperature. |
| `isotonic_fit`, `IsotonicMap`, `wilson` | Pool-adjacent-violators and the Wilson interval. |
| `fit_day_temperature`, `golden_section_min` | Temperature scaling on `[0.5, 6]` once 200 labelled symbol-days exist. |
| `brier`, `log_loss`, `reliability`, `multiclass_log_loss`, `top1_accuracy` | Scores of docs/07 §7.3. |
| `RngKey`, `rng_for`, `hash_tag` | Addressed streams: the `artha_core::rng` derivation (ChaCha8 keyed by `SHA-256(seed u64 ‖ tag u32 ‖ a u64 ‖ b u64)`, little-endian); `RngKey::outcome(seed, symbol, as_of, strategy_hash)`. |

## Invariants

- Deterministic: no wall clock, no unseeded randomness, no `HashMap`, no I/O. The only process state is a cache of Student-t quantile tables (`OnceLock`, contents depend only on `ν`).
- Filtered, never smoothed: regime filter and nowcast use data up to `as_of`; refits happen only in `on_session_open` (prefix tests).
- Every probability vector sums to 1 within 1e-9; every `Prob` has `lo ≤ p ≤ hi`; calibration is monotone (property tests).
- `simulate_outcome` is a function of the request and the key only (2,048 antithetic pairs by default).
- Cross-crate types live in `artha-core`; this crate does not re-export other crates' types.

## Numerical notes

- Student-t shocks with integer `ν` in 3..=30 come from an inverse-CDF table (closed-form CDF, cubic Hermite, exact tails; error < 1e-6 in `t`); other `ν` use Bailey's polar method. Uniforms are 32-bit halves of the ChaCha8 stream (ChaCha8 dominates the cost on Apple silicon).
- Bridge test draws a uniform only when `2·d₀·d₁/σ² < 30`; both barriers in one step → stop.
- `Draws::unit`, `Shock::draw` and `TTable::sample` are `#[inline(always)]` (WP-47): without it the conditional full-session row measured 9.7 ms against its 8 ms budget; with it 7.8–8.3 ms, and the immediate rows also got faster.
- Conditional entry model: in the minute a path enters, the stop is checked from the entry level to the minute's close, the target is not (docs/10 §3.5 rules 2 and 3); the horizon still ends `H` minutes after `as_of`.
- `pace` is clamped to `[0.1, 10]` before the intraday update.

## How to test

```bash
export CARGO_TARGET_DIR=../ARTHA-SIDDHI-workbench/cargo-target/<wp>
cargo test -p siddhi-models                 # unit, recovery and property tests
cargo bench -p siddhi-models --bench outcome # one estimate; target ≤ 4 ms
```

## Dependencies

`artha-core`, `siddhi-features` (dependency rule: `docs/02-architecture.md` §2), `rand`, `rand_chacha`, `rand_distr`, `sha2`, `thiserror`.
