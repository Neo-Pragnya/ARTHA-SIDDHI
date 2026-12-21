# 10 — Paper execution

`artha-exec` holds the broker trait, the order state machine and the **paper broker**: a simulator that decides, bar by bar, whether and at what price an order fills. It is pure — fills are a function of the order book of working orders and the market events — so it lives inside the kernel.

The simulator's stance is **conservative**: when a bar leaves the answer ambiguous, the answer that is worse for the strategy is taken. Paper fills still do not establish what a real market would have done.

## 1. Broker contract

```rust
pub trait Broker {
    /// Accept an intent. The order starts as New, or Held if its parent has not filled.
    fn submit(&mut self, intent: OrderIntent, now: Ts) -> Order;
    fn cancel(&mut self, order: OrderId, reason: &str, now: Ts) -> Option<Order>;
    /// Expire the order (with its held children) at the first minute close at or after `at` — plan expiry.
    fn set_expiry(&mut self, order: OrderId, at: Ts) -> bool;
    /// Advance by one minute close. Appends order updates and fills in OrderId order.
    fn on_minute(&mut self, ts: Ts, bars: &[(SymbolId, Bar)], quotes: &[(SymbolId, Quote)], liq: &dyn LiquidityLookup, out: &mut Vec<BrokerEvent>);
    fn on_halt(&mut self, halt: &Halt);
    fn on_session_close(&mut self, ts: Ts, out: &mut Vec<BrokerEvent>);      // Day orders expire
    /// Changes caused by submit and cancel other than the returned order (cascaded child cancels).
    fn take_events(&mut self, out: &mut Vec<BrokerEvent>);
    fn working(&self) -> &[Order];
    fn order(&self, id: OrderId) -> Option<&Order>;
}
pub trait LiquidityLookup { fn sigma_day(&self, s: SymbolId) -> Option<f64>; fn adv20(&self, s: SymbolId) -> Option<f64>; }
pub enum BrokerEvent { Updated(Order), Filled(Fill) }
pub struct PaperBroker { /* orders, per-symbol last quote, halt set, config */ }
```

`OrderIntent` carries no expiry, so the kernel passes `plan.expiry` with `set_expiry` after submitting the entry. `LiquidityLookup` lives in `artha-exec`; a missing value means zero impact.

A real broker adapter (Phase 2) implements the same trait from the shell side and delivers its events as kernel inputs.

## 2. Order life cycle

```mermaid
stateDiagram-v2
    [*] --> Held: child of an unfilled parent
    [*] --> New: accepted
    Held --> New: parent filled (quantity = parent's filled quantity)
    Held --> Cancelled: parent cancelled, expired or rejected
    New --> PartiallyFilled
    New --> Filled
    PartiallyFilled --> Filled
    New --> Cancelled
    PartiallyFilled --> Cancelled
    New --> Expired: time in force or plan expiry
    PartiallyFilled --> Expired
    [*] --> Rejected: invalid intent
```

- **Idempotency.** `submit` with a key already seen returns the existing order and creates nothing.
- **Brackets.** An approved plan produces three intents at once: the entry, and two children — a stop (`role: StopLoss`) and a limit (`role: TakeProfit`) — that share an OCO group and are `Held`. When the entry fills, the children become `New` for the filled quantity; on a further partial fill their quantity grows to match. When one child fills completely the other is cancelled; a partial fill of one reduces the other by the same amount. An order's `intent.qty` is its working quantity, so a held child reads 0 until its parent fills, and an OCO member cancelled because its sibling filled completely reads `0 / 0` filled with reason `oco` (the console adds "sibling filled"; a child cancelled with its unfilled parent says "parent not filled").
- **Expiry.** An entry not filled by `plan.expiry` is cancelled with its children; if it was partly filled the filled part keeps its children.
- **Validation at submit:** positive quantity, prices tick-aligned and positive, stop below limit for a buy stop-limit's trigger ≤ limit, sell quantity not above the position plus working sells. Failure → `Rejected` with a reason.

Where the paper broker sits in a plan's life.

![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.svg#gh-light-mode-only)
![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.dark.svg#gh-dark-mode-only)

## 3. Fill rules

Evaluated at each minute close, for each working order in `OrderId` order, against that minute's bar. Let `o, h, l, c, v` be the bar, `half` half the spread of the **previous** minute's quote (the last one known before this bar began), `imp` the impact of §4 in price terms, and `cap` the shares still available to this account in this bar (§3.6).

**No fill when:** the order was created at this step; the symbol is halted; the bar has `n = 0`; `cap = 0`.

**Fills are on the tick.** Every price below is computed with spread and impact, kept inside the bar, and then rounded to the tick **against the account**: a buy up, a sell down. A limit order still never fills worse than its limit (the limit is already on the tick, so rounding cannot cross it). The ledger, positions and trades use the fill price exactly as the fill states it: `Money::notional` does not round a price a second time, and `Σ` cash movements of a fill `= qty × px ± fees` to the micro-dollar. Slippage is measured from the rounded price.

### 3.1 Market

| Side | Price |
|---|---|
| Buy | `min(h, o + half + imp)` |
| Sell | `max(l, o − half − imp)` |

### 3.2 Limit (entry or take-profit)

| Side | Condition | Price |
|---|---|---|
| Buy at `L` | Marketable at the open: `o + half ≤ L` | `min(L, o + half + imp)` |
| | Otherwise traded through: `l ≤ L − tick` | `L` |
| | Otherwise (a touch at `L` or no trade there) | no fill |
| Sell at `L` | Gap above: `o − half ≥ L` | `L` (no improvement is credited) |
| | Otherwise traded through: `h ≥ L + tick` | `L` |
| | Otherwise | no fill |

Requiring a trade through the limit, not a touch, models queue position: a resting order at the touch is assumed not to be reached.

### 3.3 Stop (stop-loss sell at `S`)

| Condition | Price |
|---|---|
| Gap through: `o ≤ S` | `max(l, o − half − imp)` |
| Otherwise triggered inside the bar: `l ≤ S` | `max(l, S − half − imp − stop_slip)`, `stop_slip = S × stop_slippage_bps / 1e4` |
| Otherwise | no fill |

A stop never fills above `S`, and a gap fills at the open, however far below the stop that is.

### 3.4 Stop-limit (breakout buy: trigger `T`, limit `L ≥ T`)

| Condition | Result |
|---|---|
| Opens through: `o ≥ T` and `o + half ≤ L` | Fill at `min(L, o + half + imp)` |
| Opens through but beyond the limit: `o ≥ T` and `o + half > L` | Triggered; becomes a resting limit buy at `L`, evaluated from the next bar by §3.2 |
| Triggered inside the bar: `h ≥ T` | Fill at `min(L, T + half + imp)` if that is `≤ h`, else it becomes a resting limit at `L` |
| Otherwise | no fill |

### 3.5 Same-bar ambiguity

1. **Stop and target both reachable in one bar** (`l ≤ S` and `h ≥ G + tick`): the stop fills; the target is cancelled.
2. **Entry and its own stop in the same bar.** If the entry fills inside a bar whose low is at or below the plan's stop, the stop is taken to have been hit afterwards in that same bar: the child stop fills at step time by §3.3 (treated as triggered inside the bar). This is the one case where a child acts in the bar its parent filled; it exists because the bar cannot show which came first.
3. **Entry and its own target in the same bar:** the target does **not** fill in that bar.

### 3.6 Quantity and partial fills

`cap = floor(max_participation × v)` per symbol per bar, shared by that symbol's orders in `OrderId` order. An order fills `min(remaining, cap left)`. The remainder stays working: for a market order it fills in following bars at their prices; for `Tif::Ioc` it is cancelled. Exits triggered by a stop are capped the same way; an unfilled remainder of a triggered stop becomes a market sell on the next bars.

Every fill records `ref_px` — the mid at decision time for entries, the stop price for stops, the limit for targets — and `slippage_bps`, positive when the fill was worse than the reference.

### 3.7 Halts and session end

- During a halt nothing fills and nothing triggers. On the first traded bar after the halt, stops are evaluated against that bar by the gap rule.
- At session close every `Day` order expires. Under the Phase 1 policy positions are already flat by `flat_by`; an order to flatten that could not complete (halt, participation) is reported as an alert and the position is carried, visibly, into the next session with its stop — the one way a position can be held overnight, and it is flagged on the position.

## 4. Costs

**Spread.** Paid through `half` on every marketable fill.

**Impact.** A square-root law (Almgren et al. 2005; Tóth et al. 2011): the expected cost of trading `Q` shares in a name with daily volume `V` and daily volatility `σ_d` is proportional to `σ_d·√(Q/V)`.

```
imp = impact_coeff × σ_d × √(qty_this_fill / adv20) × px          impact_coeff = 0.7 (dimensionless), σ_d = sigma_day
```

**Fees.** `commission_per_share` (default 0) on every fill; on sells, a regulatory transaction fee `sec_fee_per_million × notional / 1e6` and an activity fee `taf_per_share × qty` capped at `taf_cap`. Defaults are illustrative (27.80 per million; 0.000166 per share, cap 8.30) — real rates change and must be checked before Phase 2. Fees are rounded up to the micro-dollar.

## 5. Cost estimate before the trade

Strategies and sizing need the cost before an order exists. In `artha-core::cost`:

```rust
/// Estimated round-trip cost per share for entering and exiting `qty_hint` shares.
pub fn estimate_round_trip(px: f64, spread_bps: f64, sigma_day: f64, adv20: f64, qty_hint: f64, cfg: &ExecConfig) -> f64;
//  = px × spread_bps/1e4                         (half the spread on each side)
//  + 2 × impact_coeff × sigma_day × √(qty_hint / adv20) × px
//  + px × stop_slippage_bps/1e4 × 0.5            (an exit is a stop about half the time)
//  + fees per share for one buy and one sell
```

`qty_hint` is the quantity the risk budget would buy at a stop one ATR away; the kernel supplies it. The same function is used by the outcome estimate ([07 §6](07-siddhi-inference.md)) so stated expected results are net of the same costs the simulator charges.

## 6. Shadow resolution

Calibration needs the outcome of **every** plan, funded or not, real or shadow ([07 §7](07-siddhi-inference.md), [08 §3.1](08-strategies-and-plans.md)). A shadow tracker follows each plan with the same fill rules (prices on the tick against the account, §3) for one share with no impact and no participation limit:

| Resolution | Meaning |
|---|---|
| `NotEntered` | The entry condition was never met before expiry |
| `Target` | Entered; the first target was reached before the stop |
| `Stop` | Entered; the stop was reached first (same-bar rules of §3.5 apply) |
| `Timeout` | Entered; neither by the time stop (or the session close); a one-share market sell at the last close: `max(c − half spread, min(l, c))` on the tick (sell down), with `c` and `l` the last bar's close and low and the half spread from that minute's quote, else the symbol's last valid quote (WP-44) |

```rust
pub enum ShadowOutcome { NotEntered, Target, Stop, Timeout }
pub struct PlanResolution { pub plan: PlanId, pub resolved: Ts, pub outcome: ShadowOutcome, pub r: f64, pub mae_r: f64, pub mfe_r: f64, pub entered: Option<Ts> }
```

Before WP-44 a timeout was marked at the close itself, so a shadow case beat the broker's market exit by half a spread on every timeout; the null-market check found it (paired over development seeds 11–90, shadow minus real trade +0.043 R on timeouts against +0.006 R on stops). The exit now pays the spread as the broker's market exit does.

`PlanResolution` is a core type and is emitted as `OutputBody::PlanResolved(PlanResolution)`; resolutions are stored in a `resolutions` table (`run_id, plan_id, json`). The shadow tracker shares no state with the real broker.

Shadow plans (`status = Shadow`) are followed exactly like real plans; they are the only thing the shadow tracker gives them, since they never reach the broker. A shadow plan replaced by a real plan before it entered is untracked and never resolved (`Superseded`); one that has entered runs on beside the real plan. After a shadow plan resolves, its (strategy, symbol) starts the shadow cool-down of [08 §3.1](08-strategies-and-plans.md). During burn-in ([11 §8](11-evaluation-and-backtest.md)) the tracker is the only part of execution that runs.

## 7. Configuration (in `artha-core`)

```rust
pub struct ExecConfig {
    pub version: u32,                 // 1
    pub max_participation: f64,       // 0.10  of a bar's volume
    pub impact_coeff: f64,            // 0.7
    pub stop_slippage_bps: f64,       // 5.0
    pub commission_per_share: f64,    // 0.0
    pub sec_fee_per_million: f64,     // 27.80   illustrative
    pub taf_per_share: f64,           // 0.000166 illustrative
    pub taf_cap: f64,                 // 8.30     illustrative
    pub same_bar_stop: bool,          // true  (§3.5 rule 2)
}
```

## 8. Tests

- **Table-driven fills:** for each order kind, one bar per row of §3 with the expected quantity and price.
- **Properties** (random bars and orders): a buy never fills outside `[l, h]`, never above its limit; a sell stop never above its stop; no fill in the creation step; filled quantity never above the order's or the bar's cap; fills and updates come out in `OrderId` order; total filled over an order's life equals its final `filled_qty`.
- **Brackets:** children quantity tracks the parent's fills; OCO cancels and reduces correctly; expiry of a partly filled entry keeps its children.
- **Conservatism:** on a bar where both stop and target are reachable the result is the stop; a gap through a stop fills at the open.
- **Halts:** nothing fills during a halt; the reopening gap is taken.
- **Shadow:** on the same bars with unlimited liquidity, the shadow outcome matches the real broker's outcome for a one-share order.
- **Costs:** the impact formula against hand-computed values; fee rounding.

## 9. Implementation notes (`artha-exec`)

Readings of this page the implementation makes, where the text above leaves a choice:

- **Previous quote.** `half` uses the last quote received before the bar; for a symbol's very first bar, when none exists, the quote delivered with that bar is used. "Mid at decision time" is the last quote known at `submit`; without one, the reference is the limit (or trigger) price, or the fill bar's open for a market order.
- **Impact price.** `px` in the impact formula is the bar's open.
- **Range.** Every buy price is clamped into `[l, h]` (a limit traded through that lies above `h` fills at `h`). A sell limit gapped through keeps its limit even below `l` (§3.2, no improvement credited).
- **Tick.** After the clamp the price goes to the tick against the account (`rules::to_tick`: buy up, sell down; within 1e-6 of a tick counts as on it). Bars are on the tick, so a buy stays inside `[l, h]` and a sell stays at or above `l`. The shadow tracker applies the same rounding to its entries and stop exits; targets and timeouts are already on the tick.
- **Phase 1 kinds.** Fill rules exist for market (both sides), limit (both sides), sell stops and buy stop-limits; a buy stop or a sell stop-limit is rejected at submit.
- **Sell check.** "Sell quantity not above the position plus working sells" is read as: a sell without a parent may not exceed the broker's position less the remaining quantity of working sells, an OCO group counted once. Bracket children are sized from the parent's fills and are not checked. An `Exit` for shares a bracket protects needs the bracket's children cancelled first.
- **Triggered stop.** When a stop triggers (§3.3), its OCO siblings are cancelled at once (§3.5 rule 1 also stops the target filling in that bar, whatever the order ids). Its unfilled remainder is a market sell at the following bars' prices (§3.6), which can lie above the stop if the price has recovered; the bar that triggers it never fills above the stop.
- **Bracket exit before the entry is done.** If a stop or target acts while its entry still works, the entry's remainder is cancelled, so no new shares are bought without protection.
- **Session close.** Day orders expire, except a working stop-loss, which is carried with the position it protects (§3.7); its triggered remainder sells on the next session's first bars.
- **`same_bar_stop`** switches §3.5 rule 2 (as §7 says); rule 1 always applies.
- **Shadow.** Long plans only, first target only. `r = (exit − entry fill) / r_per_share`, gross, one share; excursions as in [11 §2](11-evaluation-and-backtest.md), the entry bar included. A plan still open at session close resolves there: `Timeout` at the last close if entered, otherwise `NotEntered`.

## References

- Almgren, R., Thum, C., Hauptmann, E. and Li, H. (2005). Direct estimation of equity market impact. *Risk* 18.
- Almgren, R. and Chriss, N. (2000). Optimal execution of portfolio transactions. *Journal of Risk* 3.
- Tóth, B., Lemperière, Y., Deremble, C., de Lataillade, J., Kockelkoren, J. and Bouchaud, J.-P. (2011). Anomalous price impact and the critical nature of liquidity in financial markets. *Physical Review X* 1.
