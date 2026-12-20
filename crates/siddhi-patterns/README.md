# siddhi-patterns

Intraday day-type hypotheses, multi-day episode hypotheses and the pump-pattern flag ([docs/07 §4–5](../../docs/07-siddhi-inference.md), [docs/06 §6.4](../../docs/06-features-and-screener.md)). Results are on a synthetic market.

## Public surface

- `DayTypeFilter`, one per symbol. Build it with `new(nu)` or `from_config(&SiddhiConfig)`. Call `reset(sigma_day_open, open_px)` at the open and `on_bar_5m(close, minute) -> bool` on each 5-minute close (`minute` is minutes since the open at the bar's close, 5…390). Read it with `posterior(&prior, temperature, as_of) -> DayTypePosterior`, or with `class_probs(&prior, temperature)`, which is cheaper and meant for fitting the temperature. Also: `replay(nu, sigma, open, &[(minute, close)])`, `best_templates()`, `llrs()`, `step()`.
- `day_type_hypotheses(&post, &intraday, sigma_day)` gives the five intraday `PatternHypothesis` with template and feature evidence.
- `day_type_prior(&[u32; 5])` gives the prior from label counts, with five pseudo-counts per class.
- `label_day(&[Bar], sigma_day) -> PatternKind` and `SessionShape` give the retrospective label, after the close only.
- `episode_scores(&daily, &intraday, Option<&DayTypePosterior>, sigma_day)` gives the six episode hypotheses.
- `pump_risk(&SymbolInfo, &FeatureSet) -> PumpRisk` gives the "pump-pattern risk" score. It is never an accusation.
- Helpers: `templates::{BANK, TemplateBank, Template, STEPS, DELTA}`, `ramp`, `log_sum_exp`, `prob_of`.

## How it works

- The 81 templates (36 SpikeFade, 4 TrendUp, 36 PlungeRecover, 4 TrendDown, 1 Range) are sampled once on the 79-point grid `τ_j = j/78`, with `m′_j` and `½·m′_j²·Δ` precomputed. Each bar adds `(m′_j·Δx_j − ½·m′_j²·Δ)/ν²` to each template. A missing bar is scored exactly, as one increment over `k` steps.
- `x = ln(close/open)/sigma_day`, where `sigma_day` is fixed at the open.
- Posterior: `ln L_k = LSE_θ(ℓ/T) − ln n_k`, normalised with log-sum-exp. The interval is the spread of the posteriors at `T/1.5` and `1.5·T`, widened to at least ±0.05. Status is `Uncalibrated` with `n = 0`; the caller sets both once the temperature has been fitted.
- `type_drift_paths[k][i]` (WP-47) is day type *k*'s own path: its templates weighted by their within-type posterior share. `Σ_k p_k·type_drift_paths[k] = drift_path`; the conditional outcome model gives each pair of paths one type's path.
- `drift_path[i]` is the posterior-weighted template move over remaining step `step + i + 1`, in `sigma_day` per step. It sums to the expected remaining normalised move.

## Dependencies

`artha-core`, `siddhi-features`, `siddhi-models` (dependency rule: `docs/02-architecture.md` §2). The last two are declared but not used yet.

## Invariants

- Deterministic and pure: no wall clock, no randomness, no `HashMap`, no I/O. Templates are in a fixed order.
- Filtered only: the filter reads closes at or before the bar it is fed. `label_day` uses a completed session and never feeds the filter.
- At every step, probabilities are finite, lie in [0, 1], sum to 1 and satisfy `lo ≤ p ≤ hi` (property-tested).
- Feeding bars one at a time gives exactly the same result as `replay`.
- Every public item has a one-line doc comment.

## How to test

```bash
export CARGO_TARGET_DIR=../ARTHA-SIDDHI-workbench/cargo-target/<wp>
cargo test -p siddhi-patterns -- --nocapture   # prints the simulated-path acceptance table
cargo clippy -p siddhi-patterns --all-targets -- -D warnings
```
