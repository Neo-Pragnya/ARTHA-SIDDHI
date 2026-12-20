# artha-strategy

Strategy trait, registry and the six Phase 1 playbooks (docs/08). Pure. Strategies never size, check
limits or place orders. Every playbook is an unvalidated research hypothesis on a synthetic market.

## Public surface

- `Strategy` — `id`, `version`, `buckets`, `propose(ctx) -> Proposal`, `invalidated(ctx, plan)`.
- `StrategyContext` — everything a strategy reads (docs/08 §1 plus `flat_by` and `qty_hint`).
- `Proposal::{Plan(PlanDraft), Abstain(code, evidence), Skip}`; `PlanDraft::into_plan(id, outcome)`,
  `entry_px()`, `horizon_min()`.
- `Registry::from_config(&StrategiesConfig)`, `eligible(bucket)`, `get`, `entry`, `entries`,
  `set_enabled`, `unavailable`; `UNAVAILABLE` lists `premarket_gap_long` and `overnight_drift_long`.
- `data_rejection(candidate)` (WP-46a): the first data reason the screener rejected a candidate for
  (`NotWarm`, `StaleData`, `Halted`, in that order) with the evidence `candidate.eligible`, or `None`;
  `pre_checks` uses it for row 1, and the kernel uses it to record row 1 for ineligible candidates.
- Common rules (docs/08 §3): `pre_checks` (rows 1–4), `plan_checks` (5–6), `edge_check` (7),
  `common_rules` (1–7 in order) returning `Verdict::{Pass, Abstain, Skip}`; `cap_per_scan` (row 8).
- `playbooks::{OrbLong, VwapPullbackLong, PlungeReclaimLong, RangeRevertLong, RangeBreakLong,
  PowerHourLong}` with their `*Params` (`NAMES`, `from_map`), `build`, `param_names`, `PLAYBOOK_IDS`.
- Tick helpers: `tick`, `ceil_tick`, `floor_tick`, `round_tick`.

## Kernel flow

`Registry::eligible(bucket)` → `propose` → for a `Plan`: `pre_checks` → outcome estimate for
`horizon_min()` → `common_rules` → `cap_per_scan` over the scan's passing plans → `into_plan`.

## Dependencies

`artha-core`, `serde` (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Pure functions of `StrategyContext`; a strategy holds only its parameters.
- Parameters come only from `StrategyConfig.params`; a missing, non-finite or unknown name is a
  configuration error, so nothing is hidden in code.
- `Abstain` only when the playbook's forming condition held; otherwise `Skip`.
- Every plan: long, `stop < entry < target` on the tick (stop and target rounded down), `r_per_share > 0`,
  one target with fraction 1, `created < expiry < time_stop ≤ flat_by`.
- Deterministic: no wall clock, no randomness, no `HashMap`, no I/O.

## Testing

```bash
cargo test -p artha-strategy
```

Per playbook a proposing, a forming-but-abstaining and skip cases, invalidation codes, a JSON snapshot of
the six proposals, a property test of the plan invariants, every row of §3, and the registry against
`config/strategies.toml`. The engine-level tests of 08 §7 (day-type gallery, seed-7 snapshot) wait for WP-30.
