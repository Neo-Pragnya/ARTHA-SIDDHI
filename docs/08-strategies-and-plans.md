# 08 — Strategies and plans

A strategy is a pure function from evidence to a conditional trade plan or an abstention. It never sizes, never checks limits and never places an order. `artha-strategy` holds the trait, the registry and the Phase 1 playbooks.

Every playbook here is a **research hypothesis** taken from the pattern registry of the identity document ([research/00 §7](research/00-identity.md)). None is validated. The purpose of Phase 1 is to make each one measurable.

## 1. Contract

```rust
pub struct StrategyContext<'a> {
    pub as_of: Ts,
    pub day: TradingDay,
    pub bucket: Option<BucketId>,
    pub minute_of_session: u16,
    pub symbol: &'a SymbolInfo,
    pub features: &'a FeatureSet,
    pub candidate: &'a ScreenerCandidate,
    pub inference: &'a InferenceResult,
    pub day_type: &'a DayTypePosterior,      // probabilities plus the mean drift path (doc 07 §4.3)
    pub session: &'a SessionBounds,
    pub cost: &'a ExecConfig,                // for the cost estimate (doc 10 §5)
    pub flat_by: Ts,                         // Policy::flat_by on this day; caps every time stop
    pub qty_hint: f64,                       // shares the risk budget buys at a one-ATR stop (doc 10 §5); from the kernel
    pub has_position: bool,
    pub has_live_plan: bool,                 // this strategy already has a plan working on this symbol
    pub last_stop_out: Option<Ts>,           // most recent stop-out on this symbol today
}

pub enum Proposal {
    Plan(PlanDraft),                         // a TradePlan without id, outcome and status — the kernel fills those
    Abstain(AbstainCode, Vec<Evidence>),
    Skip,                                    // not applicable (wrong bucket, no setup forming): not recorded
}

pub trait Strategy: Send + Sync {
    fn id(&self) -> &'static str;
    fn version(&self) -> u32;
    fn buckets(&self) -> &'static [BucketId];
    fn propose(&self, ctx: &StrategyContext<'_>) -> Proposal;
    fn invalidated(&self, ctx: &StrategyContext<'_>, plan: &TradePlan) -> Option<String>;   // for an open position; returns the invalidation code
}

pub struct Registry { /* strategies by id, with enabled flags and parameters from StrategiesConfig */ }
impl Registry {
    pub fn from_config(cfg: &StrategiesConfig) -> Result<Self, CoreError>;
    pub fn eligible(&self, bucket: Option<BucketId>) -> impl Iterator<Item = &dyn Strategy>;
}
```

`Skip` against `Abstain`: an abstention is recorded only when a setup was **forming** — the playbook's precondition held — and something specific stopped it. That keeps the abstention list meaningful.

The kernel, not the strategy, then: assigns the id, asks `siddhi-models` for the `OutcomeEstimate`, applies the common rules of §3, and emits `PlanProposed` or `Abstained`.

In `artha-strategy`: `PlanDraft::into_plan(id, outcome)` makes the `TradePlan`; `PlanDraft::horizon_min()` is the outcome horizon (creation to time stop). `Proposal::Abstain` from a playbook is always `NoSetup` with the evidence of every forming and setup check.

The life of one plan, from proposal to evaluation. Pages [09](09-portfolio-and-risk.md) and [10](10-paper-execution.md) describe the sizing, gate and fill stages.

![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.svg#gh-light-mode-only)
![Animated flow of a plan's life: proposal, allocation, risk gate (or rejected), bracket orders, fills, ledger, trade; shadow plans skip sizing; both resolve and feed calibration](assets/flows/plan-life.dark.svg#gh-dark-mode-only)

## 2. Time buckets

Buckets are **capital envelopes by time of day**. The source notes give seven weights that sum to 110%. They are stored here as exact fractions of 110 (the normalised illustration), and the whole table is marked `illustrative: true` in the policy until the owner approves weights.

| Bucket | Window (ET) | Source weight | Stored weight | Phase 1 default | Playbooks |
|---|---|---|---|---|---|
| Premarket | 07:00–09:30 | 10% | 10/110 | **disabled** | — (later: catalyst gap) |
| Open | 09:30–10:30 | 25% | 25/110 | enabled | Opening-range breakout |
| LateMorning | 10:30–11:30 | 15% | 15/110 | enabled | VWAP pullback, plunge reclaim |
| Midday | 11:30–13:30 | 10% | 10/110 | enabled | Range reversion (off by default → abstains) |
| Observation | 13:30–14:00 | — | 0 | no new entries | — |
| Afternoon | 14:00–15:00 | 15% | 15/110 | enabled | Range break, VWAP pullback |
| PowerHour | 15:00–16:00 | 10% | 10/110 | enabled; no entries after 15:40 | Late continuation |
| Overnight | 15:50 → next open | 25% | 25/110 | **disabled** | — (later: overnight research) |

Rules:

1. A bucket's envelope is `weight × equity at session open`. Disabled buckets' capital stays in cash; it is **not** redistributed. With the defaults at most 75/110 ≈ 68% of equity can be deployed in a session.
2. A position belongs to the bucket in which its plan was created and uses that bucket's envelope until it is closed, even if it is held into a later bucket.
3. Because the account is a cash account and sale proceeds settle the next session ([09 §2](09-portfolio-and-risk.md)), a bucket's envelope is not refilled by exits during the day.
4. Tags such as catalyst, large cap or swing are eligibility labels on a candidate, not a second allocation of the same capital.
5. Everything is flat by `flat_by` (15:50) under the Phase 1 policy: no overnight exposure.
6. Early-close sessions scale the windows: buckets ending after the early close are cut at 10 minutes before it; PowerHour becomes the last hour.

## 3. Common rules (applied by the kernel to every proposal)

| Rule | Default | Result when it fails |
|---|---|---|
| Candidate is eligible and inference did not abstain | — | `Abstain(StaleData \| NotWarm \| Halted)` |
| Regime is not hostile: `P(Stress) < 0.5` when the regime is warm | 0.5 | `Abstain(RegimeBlocked)` |
| No open position in the symbol and no live real plan from this strategy (a live shadow plan does not count) | — | `Skip` |
| Cool-down after a stop-out on the symbol | 30 min | `Skip` |
| Stop distance sane: `0.4·atr_5m ≤ r_per_share ≤ 3·atr_5m` and `r_per_share ≥ 3 × spread` | — | `Abstain(NoSetup)` |
| Reward to risk: `(target − entry)/r_per_share ≥ min_rr` | 1.2 | `Abstain(NoSetup)` |
| Edge after costs: `exp_r_net_lo ≥ min_edge_r` | 0.05 | `Abstain(CostsExceedEdge)` if `exp_r_gross ≥ min_edge_r`, else `Abstain(NegativeEdge)` |
| At most `max_plans_per_scan` new plans per scan, best `exp_r_net_lo` first | 6 | the rest `Abstain(LowConfidence)` |

Prices in a plan are rounded to the tick, the stop downward and the target downward for a long.

### 3.1 Shadow plans and burn-in

A setup that passes rows 1–6 is *well formed*: it has an entry, a stop, a target, a sane stop distance and enough reward to risk, and the kernel has already estimated its outcome to apply row 7. If it then fails row 7 (edge) or row 8 (cap per scan), the kernel emits the abstention as above **and** keeps the plan as a *shadow plan*: `status = Shadow`, `shadow_reason = Some(code)`, and the abstention's `plan` names it. A shadow plan is emitted as `PlanProposed`, followed by the shadow tracker ([10 §6](10-paper-execution.md)) and resolved like any other plan; its resolution enters the calibration set ([07 §7.1](07-siddhi-inference.md)). It is never ranked, sized, sent to the risk gate or turned into an order, and reserves no cash, bucket budget or slot: the portfolio and risk crates never see it. Shadow plans do not count in `plans_proposed`.

| Rule | Default | Field in `StrategiesConfig` |
|---|---|---|
| Shadow plans are kept | true | `shadow_enabled` |
| At most one tracked case per (strategy, symbol): no new shadow plan while a real or shadow plan from the same strategy is live on the symbol | — | — |
| A real plan takes the place of a live shadow plan from the same strategy and symbol that has not entered: the shadow plan becomes `Superseded` (reason `superseded by plan N`) and is not resolved. One that has entered runs on to its resolution and does not block the real plan | — | — |
| After a shadow plan resolves, no new shadow plan for that (strategy, symbol) for | 30 min | `shadow_cooldown_min` |
| New shadow plans per scan, highest `p_raw` first, ties by input position | 12 | `max_shadow_per_scan` |
| Live shadow plans in total; above this no new ones are made | 400 | `max_live_shadow` |

Real plans of a scan take their ids first, in input order; shadow plans follow in the order chosen. Only long setups with targets become shadow plans.

**Burn-in.** During the burn-in sessions of a run ([11 §8](11-evaluation-and-backtest.md)) every well-formed setup — whether or not it passes rows 7 and 8 — becomes a shadow plan with `shadow_reason = BurnIn` and an `Abstain(BurnIn)`; there are no real plans. `max_shadow_per_scan` does not apply during burn-in; `max_live_shadow`, the one-case rule and the cool-down do. Burn-in shadow plans are made whatever `shadow_enabled` says.

Why this is statistically sound: isotonic regression estimates `E[outcome | p_raw]`. Selecting cases on a function of `p_raw` does not bias that estimate, but it removes the lower part of the range, so the map had no support where it was needed. Shadow plans give the map the whole range; the cool-down and the one-case rule keep near-duplicate cases from inflating `n` ([ADR 015](adr/README.md#015--how-calibration-starts)).

In `artha-strategy` the rows are `pre_checks` (rows 1–4, no plan needed, so the kernel can run them before the outcome estimate), `plan_checks` (5–6), `edge_check` (7), all three in order as `common_rules`, and `cap_per_scan` (8; ties by input position). Readings: row 1 abstains with `NotWarm`, `StaleData` or `Halted` when the candidate's rejections include one (in that order), skips an ineligible candidate rejected for any other reason, and passes an inference abstention through with its code (including `LowConfidence`). A missing `atr_5m` or `spread_bps` fails row 5. Entry triggers and stop-limit limits are rounded up to the tick; limit prices to the nearest tick. `r_per_share` is the planned entry (limit, or stop trigger) minus the rounded stop. Expiry is `min(created + expiry, time_stop − 1 min)`; with no minute left before `flat_by` a playbook skips.

## 4. Playbooks

All long-only. `ATR` is `atr_5m`; `σ` is `sigma_day`; `p(X)` is the calibrated day-type probability. Horizons are minutes from plan creation. "Forming" is the precondition that turns a non-proposal into a recorded abstention.

### 4.1 `orb_long` — opening-range breakout (Open)

Hypothesis: a break of the first 15 minutes' high on high relative volume continues on trend days.

| | |
|---|---|
| Active | 09:45–10:25 |
| Forming | `or_high` exists, `last ≥ or_high − 0.25·ATR`, `rvol_tod ≥ 1.2` |
| Setup | `rvol_tod ≥ 1.5`; `last > vwap`; `p(TrendUp) ≥ 0.35`; `p(SpikeFade) ≤ 0.35`; `gap_pct ≤ 3σ` (not chasing an exhausted gap) |
| Entry | `StopLimit { trigger: or_high + tick, limit: trigger + 0.10·ATR }` |
| Stop | `entry − clamp(entry − (or_high + or_low)/2, 0.8·ATR, 1.8·ATR)` |
| Target | `entry + 2.0·R` |
| Expiry / horizon | entry within 20 min; time stop 120 min |
| Invalidation | `close_below_or_mid` (a 5-minute close below the opening-range midpoint) |
| Thesis | TrendUp |

### 4.2 `vwap_pullback_long` — pullback to VWAP in an up-trend (LateMorning, Afternoon)

Hypothesis: on a trend day the first orderly pullbacks to VWAP are bought.

| | |
|---|---|
| Forming | `ret_open ≥ 0.6σ` and `above_vwap_frac ≥ 0.6` |
| Setup | `ret_open ≥ 0.8σ`; `above_vwap_frac ≥ 0.7`; `higher_lows ≥ 2`; `p(TrendUp) ≥ 0.40`; `−0.3 ≤ vwap_dist_atr ≤ 0.8`; `0.25 ≤ pullback_depth ≤ 0.60`; `ret_5m > 0` (the pullback has turned) |
| Entry | `Limit { px: last }` |
| Stop | `min(last_pivot_low, vwap) − 0.3·ATR` |
| Target | `day_high` if that gives at least `1.2·R`, else `entry + 2.0·R` |
| Expiry / horizon | 10 min; time stop 150 min |
| Invalidation | `close_below_vwap_2bars` |
| Thesis | TrendUp |

### 4.3 `plunge_reclaim_long` — reversal after a morning plunge (LateMorning)

Hypothesis: after an early plunge, a confirmed higher low and a reclaim of VWAP lead back toward the open.

| | |
|---|---|
| Forming | `ret_open ≤ −0.5σ` at some point today (`(day_low − session_open)/session_open ≤ −0.8σ`) and `lod_age_min ≥ 15` |
| Setup | `p(PlungeRecover) ≥ 0.40`; `lod_age_min ≥ 20`; `higher_lows ≥ 1`; `0 ≤ vwap_dist_atr ≤ 0.8`; `vwap_cross_count ≤ 3` |
| Entry | `StopLimit { trigger: high_30m + tick, limit: trigger + 0.10·ATR }` |
| Stop | `last_pivot_low − 0.2·ATR` |
| Target | `session_open` if that gives at least `1.2·R`, else `entry + 2.0·R` |
| Expiry / horizon | 15 min; time stop 120 min |
| Invalidation | `new_low_of_day` |
| Thesis | PlungeRecover |

### 4.4 `range_revert_long` — range reversion (Midday) — **disabled by default**

Hypothesis: on a range day, the lower edge reverts to VWAP. Midday is where the identity document says to abstain unless the net range covers costs, so this playbook ships off.

| | |
|---|---|
| Forming | `p(Range) ≥ 0.45` and `range_pos ≤ 0.30` |
| Setup | `p(Range) ≥ 0.55`; `adx_5m < 18`; `range_pos ≤ 0.20`; `(vwap − last) ≥ 4 × est_cost_per_share` |
| Entry | `Limit { px: last }` |
| Stop | `day_low − 0.6·ATR` |
| Target | `vwap` |
| Expiry / horizon | 10 min; time stop 90 min |
| Invalidation | `adx_rising_above_25` |
| Thesis | Range |

### 4.5 `range_break_long` — afternoon range break (Afternoon)

Hypothesis: an up day that tightens after lunch resumes when the tight range breaks upward.

| | |
|---|---|
| Forming | `ret_open ≥ 0.4σ`, `last > vwap`, `range_30m_atr ≤ 2.5` |
| Setup | `ret_open ≥ 0.5σ`; `last > vwap`; `range_30m_atr ≤ 2.0`; `p(TrendUp) ≥ 0.35`; `last ≥ high_30m − 0.3·ATR` |
| Entry | `StopLimit { trigger: high_30m + tick, limit: trigger + 0.10·ATR }` |
| Stop | `low_30m − 0.2·ATR` |
| Target | `entry + 2.0·R` |
| Expiry / horizon | 20 min; time stop to `flat_by` |
| Invalidation | `close_below_vwap_2bars` |
| Thesis | TrendUp |

### 4.6 `power_hour_long` — late continuation (PowerHour)

Hypothesis: strong trend days continue into the close.

| | |
|---|---|
| Active | 15:00–15:40 |
| Forming | `ret_open ≥ 0.8σ` and `range_pos ≥ 0.65` |
| Setup | `ret_open ≥ 1.0σ`; `efficiency_30m ≥ 0.40`; `range_pos ≥ 0.75`; `p(TrendUp) ≥ 0.50`; `rvol_tod ≥ 1.0` |
| Entry | `Limit { px: last + tick }` |
| Stop | `max(vwap, last − 1.5·ATR)` |
| Target | `entry + 1.5·R` |
| Expiry / horizon | 5 min; time stop `flat_by` |
| Invalidation | `close_below_ema20_5m` |
| Thesis | TrendUp |

### 4.7 Stateless readings of the invalidation rules

Strategies hold no state, and `invalidated` is called at a 5-minute close, so: `close_below_vwap_2bars` reads the previous 5-minute close as `last·e^(−ret_5m)` and the previous VWAP as `vwap·(1 − 5·vwap_slope/1e4)`; `new_low_of_day` is `lod_age_min < minutes since the plan was created`; `adx_rising_above_25` is `adx_5m > invalidation_adx`; `close_below_or_mid` and `close_below_ema20_5m` compare `last`. `power_hour_long`'s active window keeps its distance from the close on an early close (330–370 of 390 becomes 150–190 of 210).

### 4.8 Not built in Phase 1

`premarket_gap_long` and `overnight_drift_long` are listed in the registry as `unavailable` with the policy switch each needs. Short-side playbooks (spike fade, trend down, first red day) are designed in the pattern registry and wait for the short-selling switch.

## 5. Position management

Managed by the kernel for every open position, every minute:

| Exit | Trigger | Order |
|---|---|---|
| Stop | The bracket's stop order ([10](10-paper-execution.md)) | Stop |
| Target | The bracket's limit order | Limit |
| Invalidation | `Strategy::invalidated` returns a code at a 5-minute close | Market |
| Time stop | `as_of ≥ plan.time_stop` | Market |
| Flat by | `as_of ≥ flat_by` | Market |
| Daily loss / kill | From the risk policy ([09 §5](09-portfolio-and-risk.md)) | Market |
| Manual | Console command | Market |

An exit cancels the bracket's remaining orders. Exits pass the risk gate as `RiskSubject::Exit`, which checks only that the order reduces the position.

Optional per strategy: `breakeven_at_r` — once price has reached that many R in favour, the stop moves to the entry price (off by default; a parameter to study, not a recommendation).

## 6. Configuration (in `artha-core`)

```rust
pub struct StrategiesConfig {
    pub version: u32,                         // 1
    pub min_rr: f64,                          // 1.2
    pub min_edge_r: f64,                      // 0.05
    pub max_plans_per_scan: u32,              // 6
    pub cooldown_after_stop_min: u32,         // 30
    pub stress_block: f64,                    // 0.5
    pub shadow_enabled: bool,                 // true (§3.1)
    pub shadow_cooldown_min: u32,             // 30
    pub max_shadow_per_scan: u32,             // 12
    pub max_live_shadow: u32,                 // 400
    pub strategies: Vec<StrategyConfig>,      // one per playbook, in registry order
}
pub struct StrategyConfig {
    pub id: String,
    pub enabled: bool,
    pub breakeven_at_r: Option<f64>,
    pub params: BTreeMap<String, f64>,        // thresholds of §4 by name, e.g. "min_p_trend_up" = 0.35
}
```

Each playbook documents its parameter names in its module; `config/strategies.toml` lists every one with its default so nothing is hidden in code. A strategy's `version` increases whenever its logic or defaults change, and is stamped on every plan.

## 7. Tests

- With the `day_type_gallery` script, each playbook proposes on its day type on most seeds and does not propose on the opposite type.
- Every emitted plan satisfies: `stop < entry reference < target`, tick-aligned prices, `r_per_share > 0`, target fractions summing to 1, expiry before time stop before session close.
- Table-driven cases for every row of §3.
- Shadow plans (§3.1): never an allocation, risk decision, order or ledger entry, and the portfolio is unchanged; one tracked case per (strategy, symbol); supersession; the cool-down; both caps; with `shadow_enabled = false` and no burn-in a run reproduces the output of the code before shadow plans existed.
- A snapshot test of the proposal and abstention sequence for seed 7 over one session.
