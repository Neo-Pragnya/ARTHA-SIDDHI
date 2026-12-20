# artha-exec

Broker trait, order state machine, the paper broker and its fill model ([docs/10](../../docs/10-paper-execution.md)). Pure: fills are a function of the working orders and the market events. Results are on a synthetic market and do not show what a real market would have done.

## Public surface

| Item | What it is |
|---|---|
| `Broker` | `submit`, `cancel`, `set_expiry`, `on_minute`, `on_halt`, `on_session_close`, `take_events`, `working`, `order` |
| `BrokerEvent` | `Updated(Order)` or `Filled(Fill)`; a fill is always followed by its order's `Updated` |
| `LiquidityLookup`, `LiquidityTable`, `NoImpact` | `sigma_day` and `adv20` per symbol for the impact law; missing → zero impact |
| `PaperBroker` | The simulator: `new(ExecConfig)`, `position`, `set_position`, `finished` (terminal orders), `triggered_stops` (working stop orders already triggered, for the kernel's debug fill check) |
| `ShadowTracker` | One-share shadow of every long plan: `track`, `on_minute`, `on_halt`, `on_session_close` → `PlanResolution`. A timeout (time stop or session close) sells at `max(c − half spread, min(l, c))` on the tick, as the broker's market exit would (WP-44, docs/10 §6) |
| `rules` | The §3 fill rules as pure functions of one bar (`market`, `limit`, `stop_sell`, `stop_limit_buy`, …) and `to_tick` (buy up, sell down) |
| `HaltBook` | Which symbols are halted during a minute bar |

Kernel use per minute close: `on_halt` for each `HaltChange`, then `on_minute(ts, bars, quotes, liq, out)`; after the order manager has run, `submit` each intent (bracket: entry, stop child, target child), `set_expiry(entry, plan.expiry)`, `cancel` as needed, then `take_events` for cascaded changes. `on_session_close` at the close.

## Dependencies

`artha-core` only (dependency rule: `docs/02-architecture.md` §2).

## Invariants

- Deterministic: no wall clock, no randomness, no `HashMap`, no I/O. Orders live in `Vec`s ordered by `OrderId`; every output is in `OrderId` order (the shadow tracker: `PlanId` order).
- `OrderId` and `FillId` come from the broker's own counters, starting at 1.
- No order fills in the step it was created or activated in, except a child stop under §3.5 rule 2.
- Half-spread is the previous minute's quote (this minute's only when none is known yet).
- Every fill price is on the tick, rounded against the account (buy up, sell down) after spread and impact; the shadow tracker rounds the same way.
- A buy fills within `[l, h]` and never above its limit; a stop fills at or below its stop on the bar that triggers it; a sell limit fills at its limit.
- Filled quantity per symbol per bar ≤ `floor(max_participation × v)`; an order's fills sum to its `filled_qty`.
- `Environment::Live` intents are rejected.
- Buy stops and sell stop-limits are rejected (long-only Phase 1).
- A sell without a parent must not exceed the position less working sells (an OCO group counts once). Cancel a bracket's children before submitting an `Exit` for the same shares.
- A triggered stop cancels its OCO siblings; any bracket exit acting while the entry still works cancels the entry's remainder.
- At session close `Day` orders expire, except a working stop-loss, which is carried with its position.

## How to test

```bash
export CARGO_TARGET_DIR=../ARTHA-SIDDHI-workbench/cargo-target/<wp>
cargo test -p artha-exec        # fill table (§3), brackets, halts, costs, properties, shadow agreement
cargo clippy -p artha-exec --all-targets --no-deps -- -D warnings
```
