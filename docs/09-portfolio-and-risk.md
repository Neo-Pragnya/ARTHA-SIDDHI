# 09 — Portfolio and risk

Three pure components between a proposed plan and an order:

- `artha-portfolio` — the **ledger** (cash, settlement, reservations), **positions**, **bucket envelopes**, **sizing** and the **allocator**.
- `artha-risk` — the **gate**: a fixed list of deterministic checks with reason codes, and the kill switch.

No model output reaches an order without passing the gate. The gate reads numbers; it does not ask a model anything.

## 1. Account model

A simulated **cash account**: long only, no leverage, no borrowing. Purchases are paid from settled cash. Sale proceeds settle on the next trading session (T+1) and cannot be spent before then. This is deliberately the stricter reading: the platform never assumes sale proceeds are reusable the same day.

All amounts are `Money` (integer micro-dollars). Share quantities are whole shares.

## 2. Ledger

State: `CashState { settled, unsettled, reserved }`, with `available = settled − reserved`, and a list of pending settlements `(amount, settles_on)`.

| Event | Entry kind | Effect |
|---|---|---|
| Run start | `Deposit` | `settled += starting_cash` |
| Entry order accepted by the gate | `Reserve` | `reserved += qty × reserve_px + estimated fees`, where `reserve_px` is the limit price, or for a market order `ask × (1 + market_buffer)` |
| Buy fill | `Release` then `Buy` | `reserved −=` the reservation for the filled quantity; `settled −= qty × px` |
| Fee on a fill | `Fee` | `settled −= fee` |
| Entry order cancelled, expired or rejected | `Release` | `reserved −=` the remaining reservation |
| Sell fill | `Sell` | `unsettled += qty × px − fees`; a pending settlement is recorded for the next trading day |
| Session open | `Settle` | Every pending settlement due on or before today: `unsettled −= amount`, `settled += amount` |

Rules:

- A reservation that would make `reserved > settled` is refused (`InsufficientCash`); the ledger itself rejects it even if a caller skipped the gate.
- Every entry stores the resulting `CashState`. Replaying the entries from the deposit must reproduce the current state exactly.
- Fees on a buy are paid from settled cash; fees on a sell are netted from proceeds.
- `equity = settled + unsettled + Σ qty × last_px` (rounded per position with `Money::notional`).

```rust
pub struct Ledger { /* state, pending settlements, entries since last drain, reservation per order */ }
impl Ledger {
    pub fn open(starting_cash: Money, ts: Ts) -> Self;
    pub fn reserve(&mut self, order: IntentId, amount: Money, ts: Ts) -> Result<(), LedgerError>;
    pub fn release(&mut self, order: IntentId, ts: Ts);                       // whatever remains
    pub fn apply_fill(&mut self, fill: &Fill, intent: &OrderIntent, next_day: TradingDay);
    pub fn settle(&mut self, today: TradingDay, ts: Ts);
    pub fn cash(&self) -> CashState;
    pub fn drain_entries(&mut self) -> Vec<LedgerEntry>;
    pub fn check_invariants(&self) -> Result<(), String>;
}
```

## 3. Positions and buckets

`Positions` holds one `Position` per symbol with a non-zero quantity: average price by quantity-weighted cost, realised result on each reducing fill, best and worst price seen (`mfe_px`, `mae_px`), and the plan and bucket that opened it. When a position's quantity returns to zero the book emits a `Trade` ([11 §2](11-evaluation-and-backtest.md)).

`Buckets` holds a `BucketState` per bucket for the session:

- `envelope = floor(equity_at_open × weight_num / weight_den)` if enabled, else 0. Fixed at session open.
- `reserved` moves with entry reservations; `used` increases by the notional of each buy fill and **does not decrease during the session** (§1).
- `open_risk = Σ qty × max(0, avg_px − stop_px)` over the bucket's open positions.
- `realized_day` accumulates the net result of the bucket's closed trades.

## 4. Sizing and allocation

### 4.1 Size of one plan

Inputs: the plan (`entry reference price E`, `r_per_share`, `est_cost_per_share`, `outcome`), the portfolio, the policy, the symbol's `adv20` and average minute volume today. `E` is the limit price, or the trigger for a stop-limit, or the ask for a market entry. `loss = r_per_share + est_cost_per_share` (must be > 0, else `Zero`).

**Risk fraction.** Sizing uses the same distribution of R as the edge rule ([08 §3](08-strategies-and-plans.md) row 7): the simulated target, stop and timeout outcomes, with the probability mass `p − lo` moved from the target to the stop outcome and costs subtracted from every outcome. `exp_r_net_lo` is its mean and `r2_net_lo` its second moment `E[R_net²]` ([07 §6](07-siddhi-inference.md)). The growth-optimal fraction of equity to put at risk, to second order, is

```
f* = exp_r_net_lo / r2_net_lo
```

(Kelly 1956; Thorp 2006: maximising `E[ln(1 + f·R)]` gives `f* ≈ μ/E[R²]` for small `f`). It is positive exactly when `exp_r_net_lo > 0`, so the edge rule and sizing never disagree. For a two-outcome bet it lies slightly below the exact Kelly value, which is the safe side. It is non-decreasing in `p_target.lo` for two outcomes, and with timeouts whenever `p_timeout·E[(R_target − R)(R − R_stop)] ≤ R_target·|R_stop|` over the timed-out paths (always true unless timeouts dominate and sit near the middle of the range).

The platform uses a small fraction of it and caps it: `f = min(risk_per_trade, kelly_fraction × f*)`, defaults `risk_per_trade = 0.005`, `kelly_fraction = 0.25`. `f* ≤ 0` gives zero quantity. With `kelly_enabled = false` (default true) the fraction is `f = risk_per_trade` whatever the edge: fixed-fraction sizing, used by the `exercise` preset ([11 §8](11-evaluation-and-backtest.md)) and for comparing sizing rules. `kelly_scale = f / risk_per_trade` is reported.

**Bounds** (each rounded down to whole shares):

| Bound | Formula | Default |
|---|---|---|
| `qty_by_risk` | `f × equity_at_open / loss` | — |
| `qty_by_cash` | `available / (E × (1 + market_buffer))` | buffer 0.5% |
| `qty_by_position_cap` | `max_position_frac × equity_at_open / E` | 10% |
| `qty_by_liquidity` | `min(max_adv_frac × adv20, max_participation × avg_minute_volume × fill_minutes)` | 0.5% of ADV; 10% × 10 minutes |
| `qty_by_bucket` | `(envelope − used − reserved) / E` | — |

`qty = max(0, min(bounds))`. If `qty × E < min_notional` (default $500) then `qty = 0`. `binding` names the smallest bound, ties broken in the order Risk, Cash, PositionCap, Liquidity, Bucket; `Kelly` when `f` was set by the Kelly term and risk binds. When the quantity is zero, `binding` names the bound that reached zero, checked in the order `Kelly` (when `f* ≤ 0`), Risk, Cash, PositionCap, Liquidity, Bucket, `Slots` (no position slot left), `MinNotional` (below `min_notional`); `Zero` only when nothing can be sized (`loss ≤ 0` or no reference price). The `ZeroQuantity` check of §5 carries that bound as its evidence (`RiskCheck.binding`), so a rejection reads "zero quantity: bucket envelope used up", not just "zero quantity".

### 4.2 Allocation across plans

At each scan the allocator sees every plan in status `Proposed`:

1. Order by `utility = outcome.exp_r_net_lo`, descending; ties by plan id.
2. Walk the list. Size each plan against the portfolio **as it would be after the plans already funded in this pass** (cash, bucket, open-risk and count budgets are consumed as it goes).
3. Stop funding when `max_open_positions` (positions plus working entries) or `max_open_risk` would be exceeded; later plans get `qty = 0` with the bound that stopped them.
4. Emit one `AllocationDecision` per plan, funded or not.

Plans already `Approved` or `Working` are not resized or cancelled by a later pass; they end by fill, expiry or cancellation. This is the hysteresis: the allocator compares desired with actual exposure and does nothing when the actual is already in place.

```rust
pub fn size_plan(plan: &TradePlan, pf: &PortfolioView<'_>, liq: &Liquidity, policy: &Policy) -> AllocationDecision;
pub fn allocate(plans: &[&TradePlan], pf: &PortfolioView<'_>, liq: &[Liquidity], policy: &Policy, as_of: Ts) -> Vec<AllocationDecision>;
```

## 5. Risk gate

```rust
pub fn evaluate(subject: &GateInput<'_>, pf: &PortfolioView<'_>, mkt: &MarketView<'_>, policy: &Policy, state: &mut GateState) -> RiskDecision;
```

Every check runs every time (no short circuit) so the decision shows the whole picture; `approved` is true only when all pass. `value` and `limit` are recorded for each, in the check's own unit: fractions of equity for `DailyLossLimit` and `DrawdownLimit`; dollars for `InsufficientCash`, `BucketEnvelope`, `PositionCap`, `SymbolConcentration`, `SectorCap`, `GrossExposure` and `OpenRisk` (the table below states their limits as fractions of equity; the gate records the dollar amounts those fractions give); shares for `LiquidityCap` and `ZeroQuantity`; seconds for `StaleData`; a count for `MaxOpenPositions`.

**Sign of the loss checks.** Both loss checks state a loss as a positive fraction against a positive limit, and a check passes when `value ≤ limit`: the daily check compares the day's loss as a fraction of start-of-day equity with `max_daily_loss`, the drawdown check the drawdown from peak equity with `max_drawdown`. The comparison itself is made in integer micro-dollars (`floor(limit × equity)`), so the boundary is exact. The limit actions below trigger only past the limit (`>`), so at exactly the limit the gate passes and nothing is blocked. (Until WP-33 the daily check recorded `day_pnl / equity_at_open` against `−max_daily_loss` and passed strictly below the limit.)

| Code | Passes when | Default limit |
|---|---|---|
| `EnvironmentRefused` | Environment is `Backtest` or `Paper` | — |
| `KillSwitch` | Kill switch is armed, not engaged | — |
| `DailyLossLimit` | `−day_pnl ≤ max_daily_loss × equity_at_open`, and the day's entries are not blocked. `value` = `−day_pnl / equity_at_open` (the day's loss, negative on an up day), `limit` = `max_daily_loss` | 1.5% |
| `DrawdownLimit` | `peak_equity − equity ≤ max_drawdown × peak_equity`. `value` = `drawdown` (≥ 0), `limit` = `max_drawdown` | 6% |
| `StaleData` | Latest quote and features are no older than `max_data_age` | 120 s |
| `Halted` | Symbol is not halted | — |
| `OutsideSession` | Now is inside the regular session (or pre-market when enabled) | — |
| `BucketClosed` | The plan's bucket is the current bucket, enabled, and before its entry cut-off | — |
| `SideNotAllowed` | Side is long, or shorting is enabled | long only |
| `PriceBelowMin` | `E ≥ min_price` | $5.00 |
| `PumpRisk` | Pump-pattern score `< pump_block` | 60 |
| `EventRestricted` | No catalyst of a restricted kind (`Offering`, `Promotion`) for the symbol in the last session | — |
| `ZeroQuantity` | `qty > 0` | — |
| `InvalidStop` | Stop exists, is below `E`, and `r_per_share ≥ min_stop_ticks × tick` | 3 ticks |
| `InsufficientCash` | `qty × E × (1 + buffer) + fees ≤ available` | — |
| `BucketEnvelope` | `used + reserved + qty × E ≤ envelope` | — |
| `PositionCap` | `qty × E ≤ max_position_frac × equity_at_open` | 10% |
| `SymbolConcentration` | Existing plus new exposure in the symbol `≤ max_symbol_frac × equity` | 10% |
| `SectorCap` | Sector exposure after the order `≤ max_sector_frac × equity` | 30% |
| `GrossExposure` | Gross exposure after the order `≤ max_gross_frac × equity` | 70% |
| `MaxOpenPositions` | Positions plus working entries `< max_open_positions` | 8 |
| `OpenRisk` | Open risk after the order `≤ max_open_risk × equity` | 2% |
| `LiquidityCap` | `qty ≤ max_adv_frac × adv20` | 0.5% |
| `SpreadWide` | `spread_bps ≤ max_spread_bps` | 25 |
| `OrderRate` | Orders created in the last 60 s `< max_orders_per_min` | 30 |
| `DuplicateIntent` | The idempotency key has not been seen | — |
| `OvernightNotAllowed` | The order cannot leave a position past `flat_by`, or overnight is enabled | not allowed |

Subjects:

- `Plan` — all checks.
- `Manual` (a console order) — all checks; a manual buy without a stop fails `InvalidStop`.
- `Exit` — only `EnvironmentRefused`, `Halted` (a halted symbol's exit is queued, not refused: the check passes and the broker holds the order), `DuplicateIntent`, and that the order reduces the position. Exits are never blocked by loss limits or the kill switch.

### Kill switch and loss limits

| Trigger | Action |
|---|---|
| `−day_pnl > max_daily_loss × equity_at_open` | No new entries for the rest of the session; working entries cancelled; positions keep their stops |
| `drawdown > max_drawdown` | Kill switch engages: working entries cancelled, and if `flatten_on_kill` every position is exited at market; the run continues to be observable but creates no entries until disarmed by command |
| A ledger invariant fails | Kill switch engages, run status `Halted` |
| Console command | Engage or disarm, with a reason, recorded as an input event |

Where sizing and the risk gate sit in a plan's life; a rejected plan leaves on the dashed branch.

![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.svg#gh-light-mode-only)
![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.dark.svg#gh-dark-mode-only)

## 6. Policy (in `artha-core`)

```rust
pub struct BucketWindow {
    pub id: BucketId,
    pub start: (u8, u8), pub end: (u8, u8),   // ET wall time, hour and minute; Overnight wraps to the next open
    pub weight_num: u32, pub weight_den: u32,
    pub enabled: bool,
    pub entries: bool,                        // false for Observation
    pub entry_cutoff_min: u32,                // minutes before `end` after which no entry is created (PowerHour: 20)
}

pub struct Policy {
    pub version: u32,                         // 1
    pub illustrative_buckets: bool,           // true until the owner approves weights
    pub buckets: Vec<BucketWindow>,           // doc 08 §2
    pub flat_by: (u8, u8),                    // (15, 50)
    pub allow_short: bool,                    // false
    pub allow_overnight: bool,                // false
    pub allow_premarket: bool,                // false
    pub min_price: f64,                       // 5.0
    pub risk_per_trade: f64,                  // 0.005
    pub kelly_fraction: f64,                  // 0.25
    pub kelly_enabled: bool,                  // true; false = fixed fraction `risk_per_trade`
    pub max_position_frac: f64,               // 0.10
    pub max_symbol_frac: f64,                 // 0.10
    pub max_sector_frac: f64,                 // 0.30
    pub max_gross_frac: f64,                  // 0.70
    pub max_open_positions: u32,              // 8
    pub max_open_risk: f64,                   // 0.02
    pub max_daily_loss: f64,                  // 0.015
    pub max_drawdown: f64,                    // 0.06
    pub flatten_on_kill: bool,                // true
    pub max_adv_frac: f64,                    // 0.005
    pub max_participation: f64,               // 0.10
    pub fill_minutes: u32,                    // 10
    pub min_notional: f64,                    // 500.0
    pub market_buffer: f64,                   // 0.005
    pub max_spread_bps: f64,                  // 25.0
    pub max_data_age_s: u32,                  // 120
    pub min_stop_ticks: u32,                  // 3
    pub max_orders_per_min: u32,              // 30
    pub pump_block: f64,                      // 60.0
    pub restricted_catalysts: Vec<CatalystKind>,   // [Offering, Promotion]
    pub exec: ExecConfig,                     // doc 10 §7
}
```

Every threshold here is a starting value for research, to be approved or changed by the owner; none is advice. The policy's `version` is stamped on every decision.

## 7. Tests

- **Property tests** over random sequences of reserve, fill, cancel, settle and price moves: invariants 1–8 of [13 §2](13-testing-and-gates.md) hold after every operation; the ledger replays to its state.
- **Sizing:** each bound is the binding one in a constructed case, and the one named when it reaches zero; quantity is monotone in each input; zero stop distance and negative edge give zero; `f* > 0` exactly when `exp_r_net_lo > 0`, and `f*` is non-decreasing in `p_target.lo` with everything else fixed.
- **Gate:** a table with one case per code that fails only that code, and one case that passes everything; the checks appear in the fixed order.
- **Allocator:** funding order follows utility; budgets are never exceeded in aggregate; the result is independent of the input order of plans.
- **Kill switch:** drawdown past the limit cancels entries and flattens; exits still pass the gate.

## 8. How the implementation reads this page

Decisions taken while building `artha-portfolio` and `artha-risk` (WP-13), where the text above leaves room:

- **Where the read model lives.** `PortfolioView<'a>` is defined in `artha-portfolio` (cash, equity, equity at open, peak, and borrowed slices of positions, working entries and bucket states). `artha-risk` depends on `artha-portfolio` for that type only (the dependency rule allows it: portfolio is to the left of risk); the reverse dependency does not exist. The gate's arithmetic is its own.
- **Cash per share.** The Cash and Bucket bounds of §4.1 and the `InsufficientCash` and `BucketEnvelope` checks of §5 use `unit = max(E × (1 + market_buffer), reservation price) + commission per share` (rounded up) instead of `E`: never smaller than the reservation of §2, so an approved entry's reservation always fits and invariant 2 holds. With the default (zero) commission and a limit entry this is `E × (1 + market_buffer)`, as in §4.1.
- **Reservation** of a buy: `qty × (reservation price + commission per share)`; the reservation price is the limit (stop-limit: its limit; market: `ask × (1 + market_buffer)`). On a partial fill the released share is `floor(total × filled / qty)`; the last fill releases the rest.
- **Open-risk budget in the allocator** caps `qty_by_risk` (`remaining open risk / loss per share`), so a plan may be scaled down to fit; once it leaves zero shares, this and every later plan get `qty = 0` with binding `Risk`. When `max_open_positions` is reached, later plans get `qty = 0` with binding `Slots` (added by the I-1 integration; see contract-changes). In every other case `qty = 0` means binding `Zero`. Open risk of a position without a stop is its whole cost basis; of a working entry, its unfilled quantity × `(r_per_share + est_cost_per_share)` (manual: reserved price less the stop).
- **Exposure** for `SymbolConcentration`, `SectorCap` and `GrossExposure` is the market value of positions plus the remaining reservations of working entries; `MaxOpenPositions` counts symbols with a position or a working entry once each.
- **Exits** record "reduces the position" under `SideNotAllowed` (`0 < qty ≤ held`, value = position after the order). `Halted` passes for an exit with value 1 while the symbol is halted.
- **Values.** Yes/no checks record 1 when failing and 0 otherwise, limit 0. A missing quote or feature time, or a missing spread, records `f64::MAX`. `OvernightNotAllowed` compares the last moment the entry can fill (plan expiry; now for a manual order) with `flat_by` (on an early close at most 10 minutes before the close); value = minutes past `flat_by`.
- **Loss limits.** The daily block lasts the rest of the session even if the result recovers. The kill switch engages when the drawdown crosses the limit; after a disarm the same breach does not re-engage it (the `DrawdownLimit` check still refuses entries until the drawdown is back under the limit). A console engage has the same consequences as the drawdown trigger (cancel working entries; flatten when `flatten_on_kill`).
- **Pending settlements** (WP-33). `PortfolioSnapshot.pending_settlements` sums the ledger's unsettled sale proceeds by settlement day (`{ settle_day, amount }`, ascending); the amounts add up to `cash.unsettled`, and the list is empty after the next session's open settles them.
- **Manual orders** (WP-33). A manual order's `client_ref` (made by the API) is copied onto its `RiskDecision` and onto the intents of the orders it produces; a manual order never creates a plan.
- **Ledger entries** for a reservation or its release on cancel carry `order: None`: the ledger is keyed by `IntentId`, and `LedgerEntry` has no intent field. Fill-related entries carry the fill's `OrderId`.
