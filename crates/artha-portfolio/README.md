# artha-portfolio

Ledger, positions, capital buckets, sizing and the allocator ([docs/09 §1–4](../../docs/09-portfolio-and-risk.md)). Pure.

## Public surface

- `Ledger` — cash account: `open`, `reserve` (refuses `reserved > settled`), `release`, `apply_fill` (buy: proportional release, cost, fee; sell: net proceeds to unsettled, T+1), `settle`, `cash`, `drain_entries`, `entries`, `check_invariants`. `replay(entries)` rebuilds the cash state.
- `Positions` — one `Position` per symbol, sorted: average cost, realised result per reducing fill, `mfe_px`/`mae_px`, a `Trade` (docs/11 §2) when the quantity returns to zero. `EntryMeta` says where a position came from. `position_risk` = `max(0, cost − qty × stop)`.
- `Buckets` — `BucketState` per policy bucket; `envelope = floor(equity_at_open × num / den)` if enabled.
- `Portfolio` — the aggregate the engine drives: `open`, `start_session`, `accept_entry`, `apply_fill`, `close_entry`, `mark`/`mark_all`, `set_stop`, `view`, `snapshot(as_of, &KillState)` (with `pending_settlements`: unsettled proceeds by day, also `pending_settlements()`), `drain_entries`, `check_invariants` (docs/13 §2 invariants 1–4 and 8).
- `PortfolioView<'a>` — the borrowed read model taken by `size_plan`, `allocate` and `artha_risk::evaluate`: cash, equity, equity at open, peak, and slices of positions, `WorkingEntry`s and bucket states, with helpers (`day_pnl`, `drawdown`, `open_slots`, `symbol_exposure`, `exposure_where`, `gross_committed`, `committed_risk`, `frac_of_equity`, …). Fields are public so tests can build one.
- `size_plan`, `allocate`, `Liquidity` — sizing and allocation (docs/09 §4); `entry_px`, `entry_kind`, `unit_cost`, `reservation_amount`, `liquidity_bound`.
- `LedgerError`, `PortfolioError` — refusals; both convert into `CoreError`.

## Invariants

- All cash arithmetic is integer `Money`; limits and share counts are floors, per-share costs are rounded up. Notional uses `Money::notional` at the fill's price exactly as stated (fills are on the tick).
- Sizing takes `f* = exp_r_net_lo / r2_net_lo` (`growth_fraction`), the same distribution as the edge rule; `kelly_enabled = false` sizes at `risk_per_trade`. With `qty = 0`, `binding` names the bound that reached zero (`Kelly`, then Risk … Bucket, `Slots`, `MinNotional`); `Zero` only when nothing can be sized.
- A refused operation changes nothing. Every ledger entry stores the resulting `CashState`; the entries replay from the deposit.
- Bucket `used` grows with each buy fill and never falls within a session; `reserved` and `open_risk` are derived from working entries and positions.
- Sizing and allocation consume cash and bucket room at `unit_cost` = `max(E × (1 + market_buffer), reservation price) + commission`, never less than the reservation, so a funded plan's reservation always fits.
- Deterministic: no clock, no randomness, no `HashMap` iteration reaching an output, no I/O.

## Using it (engine)

Per scan: `allocate(&plans, &pf.view(now), &liq, &policy, now)` → gate each sized plan → on approval `pf.accept_entry(&intent, EntryMeta::from_plan(&plan, regime), reservation_amount(&kind, qty, ask, &policy)?, now)` **before** evaluating the next plan. Per fill: `pf.apply_fill(&fill, &intent, next_trading_day, reason)` → emit `drain_entries()`, positions, `TradeClosed`. Cancel/expire/reject of an entry: `pf.close_entry`. Minute close: `pf.mark_all`. Session open: `pf.start_session`. In debug builds call `pf.check_invariants()` after each step and hand a failure to `artha_risk::invariant_failed`.

## Testing

```bash
export CARGO_TARGET_DIR=../ARTHA-SIDDHI-workbench/cargo-target/<wp>
cargo test -p artha-portfolio
```

Ledger rules and a ledger property test (2,000 random sequences), the trade arithmetic, each sizing bound binding in a constructed case and named when it reaches zero, zero cases, monotonicity (property), `f*` sign and monotonicity in `p_target.lo` (property), ledger cash = `qty × fill.px ± fees` to the micro-dollar (property), and allocator utility order, aggregate budgets and input-order independence (property). The cross-crate invariant property test lives in `artha-risk/tests/invariants.rs`.
