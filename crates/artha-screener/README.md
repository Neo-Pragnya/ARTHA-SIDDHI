# artha-screener

Eligibility, ranking and screener candidates (docs/06 §6). Pure.

## Public surface

- `scan(cfg, inputs: &[ScanInput], universe) -> Vec<ScreenerCandidate>` — the engine's entry point.
  Eligible symbols by rank (1-based among all eligible): the top `max_candidates` plus every held one;
  then rejected symbols by score: the best `max_rejected` plus every held one.
- `evaluate(cfg, input, universe) -> ScreenerCandidate` — one symbol, unranked.
- `ScanInput { features, vol, pump, recent_catalyst, held }` — what the screener reads per symbol.
  `pump` comes from `siddhi-patterns::pump_risk` (this crate may not depend on it); `recent_catalyst`
  is decided by the engine (credible item, `credibility ≥ 0.6`, in the last session).
- `ScreenerConfig` (+ `ScoreWeights`) — thresholds, weights, tag levels, list sizes, `excluded` tickers;
  defined in `artha_core::config` (part of `RunConfig`, file `config/screener.toml`) and re-exported here;
  `serde(default, deny_unknown_fields)`; `Default` matches docs/06.
- Building blocks: `rejections` (§6.1), `score` (§6.2), `tags` (§6.3), `ramp`, `sigma_day`,
  `is_early_session`.

## Dependencies

`artha-core`, `serde` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Deterministic: no wall clock, no randomness, no `HashMap`, no I/O.
- The result depends only on the set of inputs, never their order: ranking is by score
  (`f64::total_cmp`) then `SymbolId`.
- Every failing eligibility rule is recorded, in the order of §6.1 (with `Excluded` after `Benchmark`).
  A rule whose input is missing fails; a missing pump estimate does not reject.
- `score ∈ [0, 100]`; missing components drop out and weights renormalise; the evidence records them.
- Before `early_session_min` (09:45), Movement reads `|gap_pct|` and Structure drops out.
- Wording: "pump-pattern risk", never an accusation.
- Every public item has a one-line doc comment.

## Testing

```bash
cargo test -p artha-screener
```

Hand-computed scores, every `RejectCode` reachable, boundaries, early-session rule, every tag, top plus
held selection, and a property test that shuffling the inputs never changes the output.
