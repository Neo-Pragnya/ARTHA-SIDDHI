# artha-risk

The deterministic risk gate, limits and the kill switch ([docs/09 §5](../../docs/09-portfolio-and-risk.md)). Pure.

## Public surface

- `evaluate(&GateInput, &PortfolioView, &MarketView, &Policy, &mut GateState) -> RiskDecision` — every check runs (no short circuit), in `RiskCode` order, each with `value` and `limit`. The loss checks state a positive loss against a positive limit and pass when `value ≤ limit` (`DailyLossLimit`: `−day_pnl / equity_at_open` against `max_daily_loss`; `DrawdownLimit`: drawdown against `max_drawdown`). Plans and manual entries run all 27; exits run four. On approval the key is marked seen and one order enters the rate window. Each call takes the next `DecisionId`.
- `GateInput { env, key, subject }`, `GateSubject::{Plan { plan, alloc }, Manual(ManualEntry), Exit(ExitOrder)}`.
- `MarketView` — `now`, `day`, `bounds`, `session`, current `bucket`, the symbol's `quote`, `features_ts`, `halted`, `pump_score`, `adv20`, `catalysts` since `catalysts_since`, and the `universe` (sectors).
- `GateState` — kill switch (`engage`, `disarm`, `kill`), order-rate window (`record_order`, `orders_in_window`), idempotency keys (`seen`, `mark_seen`), the daily-loss block (`entries_blocked`, `block_entries`), the drawdown latch, decision ids.
- `check_limits(&PortfolioView, &Policy, day, now, &mut GateState) -> Vec<LimitAction>` — daily loss past the limit (`>`) → `EntriesBlocked` + `CancelWorkingEntries`; drawdown past the limit → `engage_kill`. `engage_kill` (also for the console command) → `KillEngaged`, `CancelWorkingEntries`, `FlattenAll` if `flatten_on_kill`. `invariant_failed` → `KillEngaged`, `CancelWorkingEntries` (the engine sets the run `Halted`).

## Readings of docs/09 §5

- Only `PortfolioView` (and its `WorkingEntry`) is used from `artha-portfolio`; the gate's cash and exposure arithmetic is its own, so it checks the allocator rather than trusting it.
- Cash need = `qty × (max(E × (1 + buffer), reservation price) + commission)`; `InsufficientCash` and `BucketEnvelope` both use it (an approved entry's reservation always fits).
- Exposure, open risk and position slots include working entries (remaining reservation, planned risk); slots count symbols once.
- Exit checks: `EnvironmentRefused`, `Halted` (passes, value 1 while halted: the broker queues the exit), `SideNotAllowed` meaning "reduces the position" (`0 < qty ≤ held`, value = position after), `DuplicateIntent`.
- Yes/no checks record value 1 when failing, else 0, limit 0. Missing age or spread records `MISSING` (`f64::MAX`).
- `OvernightNotAllowed`: the last moment the entry can fill (plan expiry; now for a manual order) must be before `flat_by` (on an early close, 10 minutes before the close).
- The daily-loss block lasts the session even if the result recovers. After a disarm the same drawdown breach does not re-engage the kill switch, but `DrawdownLimit` keeps refusing entries.

## Testing

```bash
export CARGO_TARGET_DIR=../ARTHA-SIDDHI-workbench/cargo-target/<wp>
cargo test -p artha-risk
```

`tests/gate.rs`: one case per code failing only that code, a passing case, fixed order, manual orders, exits, rate window, allocator–gate agreement at the bucket and cash boundaries. `tests/limits.rs`: drawdown cancels entries and flattens while exits pass; the daily block; console and invariant triggers. `tests/invariants.rs`: invariants 1–8 of docs/13 §2 after every operation of 10,000 random sequences (about 5 s in a debug build), plus a check that the sequences reach every path.
